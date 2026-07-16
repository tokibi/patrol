import Foundation
import Core

/// Coreの部品を結線し、起動処理とポーリングループを回す。
@MainActor
final class AppController {
    enum DefaultsKey {
        static let pollInterval = "pollInterval"                    // Double、デフォルト60
        static let graphQLURL = "graphQLURL"                        // String
        static let restBaseURL = "restBaseURL"                      // String
        static let notifyReviewRequested = "notifyReviewRequested"  // Bool、デフォルトtrue
        static let notifyCIFailure = "notifyCIFailure"
        static let notifyReviewDecision = "notifyReviewDecision"
        static let notifyNewNotification = "notifyNewNotification"
    }

    let state = AppState()

    private let notificationPresenter = UserNotificationPresenter()
    private let tokenProvider = TokenProvider()
    private var pollingTask: Task<Void, Never>?

    func start() {
        notificationPresenter.requestAuthorization()
        pollingTask?.cancel()
        pollingTask = Task { await run() }
    }

    // MARK: - Private

    private func run() async {
        do {
            _ = try await tokenProvider.token()
        } catch {
            state.status = .authError(message: Self.authMessage(for: error))
            return
        }

        let client = GitHubClient(
            endpoint: endpointFromDefaults(),
            session: URLSession(configuration: .ephemeral),
            token: { [tokenProvider] in try await tokenProvider.token() }
        )

        // 疎通確認。認証エラーだけはここで止め、その他はポーリング側のリトライに任せる。
        do {
            _ = try await client.viewerLogin()
        } catch GitHubClientError.unauthorized {
            state.status = .authError(message: Self.reloginMessage)
            return
        } catch {
            state.status = .networkError
        }

        let service = PollingService(
            client: client,
            refreshToken: { [tokenProvider] in _ = try await tokenProvider.token(forceRefresh: true) }
        )

        while !Task.isCancelled {
            let outcome = await service.tick()
            apply(outcome)
            if case .failed(.auth) = outcome {
                return
            }
            let interval = await service.effectiveInterval(userInterval: userPollInterval())
            try? await Task.sleep(for: .seconds(interval))
        }
    }

    private func apply(_ outcome: TickOutcome) {
        switch outcome {
        case let .updated(snapshot, events):
            state.snapshot = snapshot
            state.lastUpdated = Date()
            state.status = .ok
            print("polled: rr=\(snapshot.reviewRequested.count) my=\(snapshot.myPRs.count) "
                + "issues=\(snapshot.assignedIssues.count) notif=\(snapshot.notifications.count) "
                + "events=\(events.count)")
            for content in Notifier.contents(for: events, prefs: notificationPrefs()) {
                print("notification: [\(content.title)] \(content.body)")
                notificationPresenter.present(content)
            }
        case let .failed(error):
            switch error {
            case .network:
                state.status = .networkError
            case .auth:
                state.status = .authError(message: Self.reloginMessage)
            case let .rateLimited(until):
                state.status = .rateLimited(until: until)
            }
            print("tick failed: \(error)")
        }
    }

    // MARK: - Settings(毎tick読み直して設定変更を即反映する)

    private func userPollInterval() -> TimeInterval {
        let value = UserDefaults.standard.double(forKey: DefaultsKey.pollInterval)
        return value > 0 ? value : 60
    }

    private func notificationPrefs() -> NotificationPrefs {
        let defaults = UserDefaults.standard
        func flag(_ key: String) -> Bool {
            defaults.object(forKey: key) as? Bool ?? true
        }
        return NotificationPrefs(
            reviewRequested: flag(DefaultsKey.notifyReviewRequested),
            ciFailure: flag(DefaultsKey.notifyCIFailure),
            reviewDecision: flag(DefaultsKey.notifyReviewDecision),
            newNotification: flag(DefaultsKey.notifyNewNotification)
        )
    }

    private func endpointFromDefaults() -> GitHubEndpoint {
        let defaults = UserDefaults.standard
        let graphQL = defaults.string(forKey: DefaultsKey.graphQLURL).flatMap(URL.init(string:))
        let rest = defaults.string(forKey: DefaultsKey.restBaseURL).flatMap(URL.init(string:))
        return GitHubEndpoint(
            graphQLURL: graphQL ?? GitHubEndpoint.dotCom.graphQLURL,
            restBaseURL: rest ?? GitHubEndpoint.dotCom.restBaseURL
        )
    }

    // MARK: - Messages

    static let reloginMessage = "GitHubの認証が切れています。ターミナルで gh auth login を実行して、アプリを再起動してください。"

    private static func authMessage(for error: any Error) -> String {
        switch error {
        case TokenError.ghNotInstalled:
            return "gh CLIが見つかりません。brew install gh でインストールし、gh auth login 後にアプリを再起動してください。"
        case let TokenError.notLoggedIn(detail):
            let hint = detail.isEmpty ? "" : "(\(detail))"
            return "ghにログインしていません\(hint)。gh auth login 後にアプリを再起動してください。"
        default:
            return "トークン取得に失敗しました: \(error.localizedDescription)"
        }
    }
}

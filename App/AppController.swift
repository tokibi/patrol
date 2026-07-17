import AppKit
import Core
import Foundation
import KeyboardShortcuts

extension KeyboardShortcuts.Name {
    /// ポップオーバーのトグル。デフォルトなし(設定の録画欄で登録して初めて有効)。
    /// キーの保存はKeyboardShortcutsがUserDefaultsで管理する
    static let togglePopover = Self("togglePopover")
}

/// Coreの部品を結線し、起動処理とポーリングループを回す。
@MainActor
final class AppController {
    enum DefaultsKey {
        static let pollInterval = "pollInterval"                    // Double、デフォルト60
        static let graphQLURL = "graphQLURL"                        // String
        static let restBaseURL = "restBaseURL"                      // String
        static let notifyNewNotification = "notifyNewNotification"  // Bool、デフォルトtrue
        static let collapsedSections = "collapsedSections"          // [String](折りたたみ中のセクションid)
        static let notificationsPaneVisible = "notificationsPaneVisible"  // Bool、デフォルトtrue
        static let popoverWidth = "popoverWidth"                    // Double。旧モデルの全体幅(workColumnWidthへの初回移行にのみ読む)
        static let sidebarWidth = "sidebarWidth"                    // Double、デフォルト200
        static let workColumnWidth = "workColumnWidth"              // Double、デフォルト390(未保存なら旧popoverWidthから逆算)
        static let notificationColumnWidth = "notificationColumnWidth"  // Double、デフォルト390
        // セクションごとの通知トグルは SectionConfig(sections.v1)に移行済み
    }

    let state = AppState()

    private let sectionStore = SectionConfigStore()
    private let notificationPresenter = UserNotificationPresenter()
    private let tokenProvider = TokenProvider()
    private var pollingTask: Task<Void, Never>?
    private var sleepTask: Task<Void, Never>?
    private var rightClickMonitor: Any?
    private var client: GitHubClient?
    private var service: PollingService?

    func start() {
        notificationPresenter.requestAuthorization()
        installStatusItemMenu()
        KeyboardShortcuts.onKeyUp(for: .togglePopover) { [weak self] in
            self?.togglePopover()
        }
        pollingTask?.cancel()
        pollingTask = Task { await run() }
    }

    /// グローバルショートカットでポップオーバーをトグルする。
    /// MenuBarExtraを開く公式APIがないため、自アプリのNSStatusBarWindowから
    /// ステータスアイテムのボタンを探してperformClickする(右クリックメニューと同系統の回避策)。
    /// クリック自体がトグルなので開閉どちらもこれ1つで足り、ボタンが見つからなければ何もしない。
    private func togglePopover() {
        guard let window = NSApp.windows.first(where: { $0.className.contains("NSStatusBarWindow") }),
              let button = Self.statusBarButton(in: window.contentView) else { return }
        // 開く方向ではポップオーバーにキーフォーカスを移す(閉じる方向では効果がないだけで無害)
        NSApp.activate()
        button.performClick(nil)
    }

    private static func statusBarButton(in view: NSView?) -> NSStatusBarButton? {
        guard let view else { return nil }
        if let button = view as? NSStatusBarButton { return button }
        for subview in view.subviews {
            if let button = statusBarButton(in: subview) { return button }
        }
        return nil
    }

    /// メニューバーアイコンの右クリックでコンテキストメニュー(終了)を出す。
    /// MenuBarExtraは右クリックを公開していないため、自アプリのステータスバーウィンドウへの
    /// 右クリックイベントをローカルモニタで捕まえる(失敗しても左クリック動作には影響しない)。
    private func installStatusItemMenu() {
        rightClickMonitor = NSEvent.addLocalMonitorForEvents(matching: [.rightMouseDown]) { event in
            let handled = MainActor.assumeIsolated { () -> Bool in
                guard let window = event.window,
                      window.className.contains("NSStatusBarWindow"),
                      let contentView = window.contentView else {
                    return false
                }
                let menu = NSMenu()
                let quit = NSMenuItem(
                    title: "GHMenubarを終了",
                    action: #selector(NSApplication.terminate(_:)),
                    keyEquivalent: "q"
                )
                quit.target = NSApp
                menu.addItem(quit)
                // メニューのトップ(=positioning点)がアイコンの下端より少し下に来るようにする
                let below = contentView.isFlipped
                    ? NSPoint(x: 0, y: contentView.bounds.maxY + 6)
                    : NSPoint(x: 0, y: contentView.bounds.minY - 6)
                menu.popUp(positioning: nil, at: below, in: contentView)
                return true
            }
            return handled ? nil : event
        }
    }

    /// 待機中のsleepを中断して次のtickを即座に実行する(セクション定義の変更を即反映)
    func refreshNow() {
        sleepTask?.cancel()
    }

    /// 通知1件を既読にする。成功したらローカルからも即時除去する。
    func markNotificationRead(_ id: String) {
        guard let client, let service else { return }
        Task {
            do {
                try await client.markNotificationRead(threadID: id)
                await service.markNotificationsRead([id])
                state.snapshot?.notifications.removeAll { $0.id == id }
            } catch {
                print("mark read failed: \(error)")
            }
        }
    }

    /// 全通知を既読にする。
    func markAllNotificationsRead() {
        guard let client, let service,
              let items = state.snapshot?.notifications, !items.isEmpty else { return }
        Task {
            do {
                try await client.markAllNotificationsRead()
                await service.markNotificationsRead(Set(items.map(\.id)))
                state.snapshot?.notifications = []
            } catch {
                print("mark all read failed: \(error)")
            }
        }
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
        self.client = client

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
        self.service = service

        while !Task.isCancelled {
            // 毎tick読み直すことでセクション定義の変更を次のtickから反映する
            let configs = sectionStore.load()
            state.configs = configs
            let outcome = await service.tick(configs: configs)
            apply(outcome)
            if case .failed(.auth) = outcome {
                return
            }
            let interval = await service.effectiveInterval(userInterval: userPollInterval())
            // refreshNow()で中断できるよう、sleepを独立したTaskにする
            let sleep = Task { _ = try? await Task.sleep(for: .seconds(interval)) }
            sleepTask = sleep
            await sleep.value
        }
    }

    private func apply(_ outcome: TickOutcome) {
        switch outcome {
        case let .updated(snapshot, events):
            state.snapshot = snapshot
            state.lastUpdated = Date()
            state.status = .ok
            let counts = snapshot.sections.map { "\($0.items.count)" }.joined(separator: "/")
            print("polled: sections=[\(counts)] notif=\(snapshot.notifications.count) events=\(events.count)")
            let newNotificationEnabled = UserDefaults.standard
                .object(forKey: DefaultsKey.notifyNewNotification) as? Bool ?? true
            for content in Notifier.contents(for: events, newNotificationEnabled: newNotificationEnabled) {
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

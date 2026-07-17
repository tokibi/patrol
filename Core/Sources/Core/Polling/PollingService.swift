import Foundation

/// GitHubClientのモック差し替え点。
public protocol GitHubFetching: Sendable {
    func viewerLogin() async throws -> String
    func fetchSections(_ configs: [SectionConfig]) async throws -> [SectionFetchResult]
    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
    func fetchComment(url: URL) async throws -> CommentExcerpt
}

extension GitHubClient: GitHubFetching {}

public enum TickError: Error, Equatable {
    case network
    case auth
    case rateLimited(until: Date?)
}

public enum TickOutcome: Equatable, Sendable {
    case updated(Snapshot, [Event])
    case failed(TickError)
}

/// 1tick分のオーケストレーション: ホスト別に取得 → 前回値補完 → 差分検出 → スナップショット更新。
/// ホスト単位の失敗(認証・障害・レート制限)はそのホストのセクションだけに閉じ込め、
/// 他ホストはポーリングを続ける。全ホスト失敗時のみtick全体の失敗にする(スナップショットは保持)。
public actor PollingService {
    /// 1ホスト分の取得結果。notificationsは通知取得対象のホスト(github.com)のみ非nil
    private struct HostFetch: Sendable {
        let sections: [SectionFetchResult]
        let notifications: NotificationsResult?
    }

    private let clientFor: @Sendable (GitHubHost) -> any GitHubFetching
    private let refreshToken: @Sendable (_ hostname: String) async throws -> Void
    private let now: @Sendable () -> Date

    /// ホスト別クライアントのキャッシュ(hostnameが変わったら作り直す)
    private var clients: [String: any GitHubFetching] = [:]
    private var previousSnapshot: Snapshot?
    /// セクションごとの「最後に取得へ成功したクエリ」。クエリ変更・取得失敗の判定に使う。
    private var lastFetchedQueries: [UUID: String] = [:]
    private var lastModified: String?
    private var serverPollInterval: Int?
    /// レート制限による取得延期(ホスト単位。他ホストはスキップしない)
    private var deferUntil: [UUID: Date] = [:]
    /// 通知詳細のキャッシュ(コメントURL単位)。失敗したURLはリトライしない。
    private var commentCache: [URL: CommentExcerpt] = [:]
    private var failedCommentURLs: Set<URL> = []

    public init(
        clientFor: @escaping @Sendable (GitHubHost) -> any GitHubFetching,
        refreshToken: @escaping @Sendable (_ hostname: String) async throws -> Void = { _ in },
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.clientFor = clientFor
        self.refreshToken = refreshToken
        self.now = now
    }

    /// 単一ホスト(github.com)構成の簡便イニシャライザ。
    public init(
        client: any GitHubFetching,
        refreshToken: @escaping @Sendable () async throws -> Void = {},
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.init(
            clientFor: { _ in client },
            refreshToken: { _ in try await refreshToken() },
            now: now
        )
    }

    public func tick(configs: [SectionConfig], hosts: [GitHubHost] = [.dotCom]) async -> TickOutcome {
        let hostByID = Dictionary(hosts.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })

        // ホスト別にグループ化(定義順を保つ)。一覧にないホストのセクションはapplyでエラー表示
        var configsByHost: [UUID: [SectionConfig]] = [:]
        for config in configs {
            let hostID = config.hostID ?? GitHubHost.dotCom.id
            guard hostByID[hostID] != nil else { continue }
            configsByHost[hostID, default: []].append(config)
        }

        // 取得対象: セクションを持つホスト + 通知用のgithub.com
        var targetIDs = Set(configsByHost.keys)
        if hostByID[GitHubHost.dotCom.id] != nil {
            targetIDs.insert(GitHubHost.dotCom.id)
        }

        // レート制限延期中のホストはAPIを呼ばない
        var failures: [UUID: TickError] = [:]
        var fetchTargets: [GitHubHost] = []
        for id in targetIDs {
            guard let host = hostByID[id] else { continue }
            if let until = deferUntil[id], now() < until {
                failures[id] = .rateLimited(until: until)
            } else {
                deferUntil[id] = nil
                fetchTargets.append(host)
            }
        }

        // ホスト単位で並列取得(各ホスト内はセクション → 通知の順)
        var fetches: [UUID: HostFetch] = [:]
        let results = await withTaskGroup(of: (UUID, Result<HostFetch, TickError>).self) { group in
            for host in fetchTargets {
                let client = client(for: host)
                let hostConfigs = configsByHost[host.id] ?? []
                let includeNotifications = host.id == GitHubHost.dotCom.id
                let ifModifiedSince = includeNotifications ? lastModified : nil
                let refreshToken = refreshToken
                group.addTask {
                    let result = await Self.fetchHost(
                        client: client,
                        hostname: host.hostname,
                        configs: hostConfigs,
                        ifModifiedSince: ifModifiedSince,
                        includeNotifications: includeNotifications,
                        refreshToken: refreshToken
                    )
                    return (host.id, result)
                }
            }
            var collected: [(UUID, Result<HostFetch, TickError>)] = []
            for await entry in group {
                collected.append(entry)
            }
            return collected
        }
        for (hostID, result) in results {
            switch result {
            case let .success(fetch):
                fetches[hostID] = fetch
            case let .failure(error):
                if case let .rateLimited(until) = error {
                    deferUntil[hostID] = until
                }
                failures[hostID] = error
            }
        }

        // 全ホスト失敗は従来通りtick全体の失敗(前回スナップショットを保持)
        if fetches.isEmpty, !failures.isEmpty {
            return .failed(Self.worstError(failures.values))
        }

        let (snapshot, events) = await apply(
            configs: configs,
            hostByID: hostByID,
            configsByHost: configsByHost,
            fetches: fetches,
            failures: failures
        )
        return .updated(snapshot, events)
    }

    /// max(ユーザー設定, サーバの X-Poll-Interval)
    public func effectiveInterval(userInterval: TimeInterval) -> TimeInterval {
        max(userInterval, TimeInterval(serverPollInterval ?? 0))
    }

    /// 既読化した通知をローカル状態から取り除く。
    /// 条件付きリクエストもリセットし、次のtickで必ずサーバの最新状態を取り直す
    /// (304の前回値補完で既読分が復活しないようにするため)。
    public func markNotificationsRead(_ ids: Set<String>) {
        previousSnapshot?.notifications.removeAll { ids.contains($0.id) }
        lastModified = nil
    }

    // MARK: - Private

    private func client(for host: GitHubHost) -> any GitHubFetching {
        let key = "\(host.id.uuidString):\(host.hostname)"
        if let cached = clients[key] {
            return cached
        }
        let client = clientFor(host)
        clients[key] = client
        return client
    }

    /// 1ホスト分の取得。401は該当ホストのトークンをリフレッシュして1回だけリトライする。
    private static func fetchHost(
        client: any GitHubFetching,
        hostname: String,
        configs: [SectionConfig],
        ifModifiedSince: String?,
        includeNotifications: Bool,
        refreshToken: @Sendable (String) async throws -> Void
    ) async -> Result<HostFetch, TickError> {
        func fetchBoth() async throws -> HostFetch {
            let sections = try await client.fetchSections(configs)
            let notifications = includeNotifications
                ? try await client.fetchNotifications(ifModifiedSince: ifModifiedSince)
                : nil
            return HostFetch(sections: sections, notifications: notifications)
        }
        do {
            return .success(try await fetchBoth())
        } catch GitHubClientError.unauthorized {
            do {
                try await refreshToken(hostname)
                return .success(try await fetchBoth())
            } catch {
                return .failure(Self.tickError(for: error))
            }
        } catch {
            return .failure(Self.tickError(for: error))
        }
    }

    private static func tickError(for error: any Error) -> TickError {
        switch error {
        case GitHubClientError.unauthorized:
            .auth
        case let GitHubClientError.rateLimited(resetAt):
            .rateLimited(until: resetAt)
        default:
            .network
        }
    }

    /// auth > rateLimited > network の優先で全ホスト失敗の代表エラーを選ぶ。
    /// rateLimitedは最も早いresetを返す(その時点でどれかのホストが再開できる)。
    private static func worstError(_ errors: some Collection<TickError>) -> TickError {
        if errors.contains(.auth) {
            return .auth
        }
        var hasRateLimit = false
        var earliestReset: Date?
        for error in errors {
            if case let .rateLimited(until) = error {
                hasRateLimit = true
                if let until {
                    earliestReset = min(earliestReset ?? until, until)
                }
            }
        }
        return hasRateLimit ? .rateLimited(until: earliestReset) : .network
    }

    private static func hostErrorMessage(_ error: TickError, hostname: String) -> String {
        switch error {
        case .auth:
            "認証エラー(\(hostname))"
        case .rateLimited:
            "レート制限中(\(hostname))"
        case .network:
            "接続エラー(\(hostname))"
        }
    }

    private func apply(
        configs: [SectionConfig],
        hostByID: [UUID: GitHubHost],
        configsByHost: [UUID: [SectionConfig]],
        fetches: [UUID: HostFetch],
        failures: [UUID: TickError]
    ) async -> (Snapshot, [Event]) {
        // 通知(github.comホストの結果。取得失敗・スキップ時は前回値を維持)
        let notificationItems: [NotificationItem]
        switch fetches[GitHubHost.dotCom.id]?.notifications {
        case .none:
            notificationItems = previousSnapshot?.notifications ?? []
        case let .notModified(pollInterval):
            notificationItems = previousSnapshot?.notifications ?? []
            serverPollInterval = pollInterval ?? serverPollInterval
        case let .updated(newItems, newLastModified, pollInterval):
            if let dotComHost = hostByID[GitHubHost.dotCom.id] {
                notificationItems = await enrich(newItems, client: client(for: dotComHost))
            } else {
                notificationItems = newItems
            }
            lastModified = newLastModified ?? lastModified
            serverPollInterval = pollInterval ?? serverPollInterval
        }

        // セクション単位の取得結果(取得成功したホストの分だけ)をconfigに対応付ける
        var resultByConfigID: [UUID: SectionFetchResult] = [:]
        for (hostID, hostConfigs) in configsByHost {
            guard let fetch = fetches[hostID] else { continue }
            for (config, result) in zip(hostConfigs, fetch.sections) {
                resultByConfigID[config.id] = result
            }
        }

        let previousSections = Dictionary(
            (previousSnapshot?.sections ?? []).map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        // 「既知」判定はこのtick開始時点の値で行う(ループ内の更新に影響されないようコピー)
        let knownQueries = lastFetchedQueries

        var sections: [SectionSnapshot] = []
        for config in configs {
            let hostID = config.hostID ?? GitHubHost.dotCom.id
            guard let host = hostByID[hostID] else {
                sections.append(SectionSnapshot(id: config.id, items: [], errorMessage: "ホストが見つかりません"))
                continue
            }
            // 前tickまでに同じクエリで取得成功しているセクションだけが「既知」
            let isKnown = knownQueries[config.id] == config.query
            let previousItems = previousSections[config.id]?.items ?? []

            if let result = resultByConfigID[config.id] {
                let items: [WorkItem]
                if let fetched = result.items {
                    items = fetched
                    lastFetchedQueries[config.id] = config.query
                } else if isKnown {
                    // 取得失敗は前回値で補完(クエリが変わっていない場合のみ)
                    items = previousItems
                } else {
                    items = []
                }
                sections.append(SectionSnapshot(id: config.id, items: items, errorMessage: result.errorMessage))
            } else {
                // ホスト単位の失敗。前回値で補完し、ホスト名入りのエラーを表示する
                let message = failures[hostID].map { Self.hostErrorMessage($0, hostname: host.hostname) }
                sections.append(SectionSnapshot(
                    id: config.id,
                    items: isKnown ? previousItems : [],
                    errorMessage: message
                ))
            }
        }

        let snapshot = Snapshot(sections: sections, notifications: notificationItems)

        // クエリが変わったセクション(取得失敗中の新クエリ含む)は差分の対象から外す
        // → 「新しくマッチした」の基準は変更後に初めて成功した取得結果になる
        var effectiveOld = previousSnapshot
        if effectiveOld != nil {
            let configByID = Dictionary(configs.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            effectiveOld!.sections.removeAll { section in
                guard let config = configByID[section.id] else { return true }
                return knownQueries[section.id] != config.query
            }
        }

        let events = SnapshotDiff.events(old: effectiveOld, new: snapshot, configs: configs)
        previousSnapshot = snapshot
        return (snapshot, events)
    }

    /// 通知に最新コメントの抜粋を充填する。コメントURL単位でキャッシュし、
    /// 未取得分だけ並列で取得する。失敗はそのまま(表示は従来通り)でリトライしない。
    private func enrich(_ items: [NotificationItem], client: any GitHubFetching) async -> [NotificationItem] {
        let currentURLs = Set(items.compactMap(\.latestCommentURL))
        let pending = currentURLs.subtracting(commentCache.keys).subtracting(failedCommentURLs)

        if !pending.isEmpty {
            let fetched = await withTaskGroup(of: (URL, CommentExcerpt?).self) { group in
                for url in pending {
                    group.addTask { (url, try? await client.fetchComment(url: url)) }
                }
                var results: [(URL, CommentExcerpt?)] = []
                for await result in group {
                    results.append(result)
                }
                return results
            }
            for (url, excerpt) in fetched {
                if let excerpt {
                    commentCache[url] = excerpt
                } else {
                    failedCommentURLs.insert(url)
                }
            }
        }

        // 既読になった通知の分は捨ててキャッシュの成長を抑える
        commentCache = commentCache.filter { currentURLs.contains($0.key) }
        failedCommentURLs = failedCommentURLs.intersection(currentURLs)

        return items.map { item in
            guard let url = item.latestCommentURL, let excerpt = commentCache[url] else { return item }
            var enriched = item
            enriched.commentAuthor = excerpt.author
            enriched.commentExcerpt = excerpt.body
            enriched.commentWebURL = excerpt.htmlURL
            return enriched
        }
    }
}

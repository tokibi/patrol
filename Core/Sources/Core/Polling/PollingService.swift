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

/// 1tick分のオーケストレーション: 取得 → 前回値補完 → 差分検出 → スナップショット更新。
/// エラー時は前回スナップショットを保持する(復帰後の差分は失敗前と比較される)。
public actor PollingService {
    private let client: any GitHubFetching
    private let refreshToken: @Sendable () async throws -> Void
    private let now: @Sendable () -> Date

    private var previousSnapshot: Snapshot?
    /// セクションごとの「最後に取得へ成功したクエリ」。クエリ変更・取得失敗の判定に使う。
    private var lastFetchedQueries: [UUID: String] = [:]
    private var lastModified: String?
    private var serverPollInterval: Int?
    private var deferUntil: Date?
    /// 通知詳細のキャッシュ(コメントURL単位)。失敗したURLはリトライしない。
    private var commentCache: [URL: CommentExcerpt] = [:]
    private var failedCommentURLs: Set<URL> = []

    public init(
        client: any GitHubFetching,
        refreshToken: @escaping @Sendable () async throws -> Void = {},
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.client = client
        self.refreshToken = refreshToken
        self.now = now
    }

    public func tick(configs: [SectionConfig]) async -> TickOutcome {
        if let deferUntil, now() < deferUntil {
            return .failed(.rateLimited(until: deferUntil))
        }
        deferUntil = nil

        do {
            let (results, notifications) = try await fetchWithAuthRetry(configs)
            let (snapshot, events) = await apply(configs: configs, results: results, notifications: notifications)
            return .updated(snapshot, events)
        } catch GitHubClientError.unauthorized {
            return .failed(.auth)
        } catch let GitHubClientError.rateLimited(resetAt) {
            deferUntil = resetAt
            return .failed(.rateLimited(until: resetAt))
        } catch {
            return .failed(.network)
        }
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

    private func fetchWithAuthRetry(_ configs: [SectionConfig]) async throws -> ([SectionFetchResult], NotificationsResult) {
        do {
            return try await fetchBoth(configs)
        } catch GitHubClientError.unauthorized {
            try await refreshToken()
            return try await fetchBoth(configs)
        }
    }

    private func fetchBoth(_ configs: [SectionConfig]) async throws -> ([SectionFetchResult], NotificationsResult) {
        let sections = try await client.fetchSections(configs)
        let notifications = try await client.fetchNotifications(ifModifiedSince: lastModified)
        return (sections, notifications)
    }

    private func apply(
        configs: [SectionConfig],
        results: [SectionFetchResult],
        notifications: NotificationsResult
    ) async -> (Snapshot, [Event]) {
        let notificationItems: [NotificationItem]
        switch notifications {
        case let .notModified(pollInterval):
            // 前回スナップショットは充実化済みなのでそのまま使う
            notificationItems = previousSnapshot?.notifications ?? []
            serverPollInterval = pollInterval ?? serverPollInterval
        case let .updated(newItems, newLastModified, pollInterval):
            notificationItems = await enrich(newItems)
            lastModified = newLastModified ?? lastModified
            serverPollInterval = pollInterval ?? serverPollInterval
        }

        let previousSections = Dictionary(
            (previousSnapshot?.sections ?? []).map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        // 「既知」判定はこのtick開始時点の値で行う(ループ内の更新に影響されないようコピー)
        let knownQueries = lastFetchedQueries

        var sections: [SectionSnapshot] = []
        for (config, result) in zip(configs, results) {
            // 前tickまでに同じクエリで取得成功しているセクションだけが「既知」
            let isKnown = knownQueries[config.id] == config.query
            let items: [WorkItem]
            if let fetched = result.items {
                items = fetched
                lastFetchedQueries[config.id] = config.query
            } else if isKnown, let previous = previousSections[config.id] {
                // 取得失敗は前回値で補完(クエリが変わっていない場合のみ)
                items = previous.items
            } else {
                items = []
            }
            sections.append(SectionSnapshot(id: config.id, items: items, errorMessage: result.errorMessage))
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
    private func enrich(_ items: [NotificationItem]) async -> [NotificationItem] {
        let currentURLs = Set(items.compactMap(\.latestCommentURL))
        let pending = currentURLs.subtracting(commentCache.keys).subtracting(failedCommentURLs)

        if !pending.isEmpty {
            let client = self.client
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

import Foundation

/// GitHubClientのモック差し替え点。
public protocol GitHubFetching: Sendable {
    func viewerLogin() async throws -> String
    func fetchItems() async throws -> ItemsResult
    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult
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
    private var lastModified: String?
    private var serverPollInterval: Int?
    private var deferUntil: Date?

    public init(
        client: any GitHubFetching,
        refreshToken: @escaping @Sendable () async throws -> Void = {},
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.client = client
        self.refreshToken = refreshToken
        self.now = now
    }

    public func tick() async -> TickOutcome {
        if let deferUntil, now() < deferUntil {
            return .failed(.rateLimited(until: deferUntil))
        }
        deferUntil = nil

        do {
            let (items, notifications) = try await fetchWithAuthRetry()
            let (snapshot, events) = apply(items: items, notifications: notifications)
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

    // MARK: - Private

    private func fetchWithAuthRetry() async throws -> (ItemsResult, NotificationsResult) {
        do {
            return try await fetchBoth()
        } catch GitHubClientError.unauthorized {
            try await refreshToken()
            return try await fetchBoth()
        }
    }

    private func fetchBoth() async throws -> (ItemsResult, NotificationsResult) {
        let items = try await client.fetchItems()
        let notifications = try await client.fetchNotifications(ifModifiedSince: lastModified)
        return (items, notifications)
    }

    private func apply(items: ItemsResult, notifications: NotificationsResult) -> (Snapshot, [Event]) {
        let notificationItems: [NotificationItem]
        switch notifications {
        case let .notModified(pollInterval):
            notificationItems = previousSnapshot?.notifications ?? []
            serverPollInterval = pollInterval ?? serverPollInterval
        case let .updated(newItems, newLastModified, pollInterval):
            notificationItems = newItems
            lastModified = newLastModified ?? lastModified
            serverPollInterval = pollInterval ?? serverPollInterval
        }

        // nilセクション(GraphQL部分エラー)は前回値で補完する
        let snapshot = Snapshot(
            reviewRequested: items.reviewRequested ?? previousSnapshot?.reviewRequested ?? [],
            myPRs: items.myPRs ?? previousSnapshot?.myPRs ?? [],
            assignedIssues: items.assignedIssues ?? previousSnapshot?.assignedIssues ?? [],
            notifications: notificationItems
        )

        let events = SnapshotDiff.events(old: previousSnapshot, new: snapshot)
        previousSnapshot = snapshot
        return (snapshot, events)
    }
}

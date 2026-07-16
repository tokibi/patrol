import Foundation
import XCTest
import Core

/// 結果列を差し替え可能な `GitHubFetching` モック。呼び出し回数と受信ヘッダを記録する。
actor MockClient: GitHubFetching {
    private var itemsResults: [Result<ItemsResult, any Error>] = []
    private var notificationsResults: [Result<NotificationsResult, any Error>] = []
    private(set) var itemsCallCount = 0
    private(set) var receivedIfModifiedSince: [String?] = []

    func enqueueItems(_ result: Result<ItemsResult, any Error>) {
        itemsResults.append(result)
    }

    func enqueueNotifications(_ result: Result<NotificationsResult, any Error>) {
        notificationsResults.append(result)
    }

    func viewerLogin() async throws -> String { "tester" }

    func fetchItems() async throws -> ItemsResult {
        itemsCallCount += 1
        return try itemsResults.removeFirst().get()
    }

    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult {
        receivedIfModifiedSince.append(ifModifiedSince)
        return try notificationsResults.removeFirst().get()
    }
}

actor Counter {
    private(set) var count = 0
    func bump() { count += 1 }
}

final class MutableClock: @unchecked Sendable {
    private let lock = NSLock()
    private var current: Date

    init(_ now: Date) { self.current = now }

    var now: Date { lock.withLock { current } }

    func advance(to date: Date) {
        lock.withLock { current = date }
    }
}

private func items(
    reviewRequested: [PullRequest]? = [],
    myPRs: [PullRequest]? = [],
    issues: [Issue]? = []
) -> ItemsResult {
    ItemsResult(reviewRequested: reviewRequested, myPRs: myPRs, assignedIssues: issues)
}

final class PollingServiceTests: XCTestCase {
    func testTwoSuccessfulTicksDetectDiffAndSendIfModifiedSince() async {
        let prA = TestData.pr(id: "A")
        let client = MockClient()
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueItems(.success(items(reviewRequested: [prA])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: "LM2", pollInterval: nil)))
        let service = PollingService(client: client)

        let first = await service.tick()
        let second = await service.tick()

        XCTAssertEqual(first, .updated(TestData.snapshot(), []))
        XCTAssertEqual(second, .updated(TestData.snapshot(reviewRequested: [prA]), [.newReviewRequest(prA)]))
        let received = await client.receivedIfModifiedSince
        XCTAssertEqual(received, [nil, "LM1"])
    }

    func testNotModifiedKeepsPreviousNotificationsWithoutReNotifying() async {
        let notifX = TestData.notification(id: "X")
        let client = MockClient()
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.updated(items: [notifX], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = PollingService(client: client)

        _ = await service.tick()
        let second = await service.tick()

        XCTAssertEqual(second, .updated(TestData.snapshot(notifications: [notifX]), []))
    }

    func testPartialErrorFillsSectionFromPreviousSnapshot() async {
        let prM = TestData.pr(id: "M")
        let client = MockClient()
        await client.enqueueItems(.success(items(myPRs: [prM])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: nil)))
        await client.enqueueItems(.success(items(myPRs: nil)))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: nil)))
        let service = PollingService(client: client)

        _ = await service.tick()
        let second = await service.tick()

        XCTAssertEqual(second, .updated(TestData.snapshot(myPRs: [prM]), []))
    }

    func testNetworkErrorKeepsSnapshotAndDiffsAgainstPreFailureState() async {
        let prA = TestData.pr(id: "A")
        let client = MockClient()
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: nil)))
        await client.enqueueItems(.failure(URLError(.notConnectedToInternet)))
        await client.enqueueItems(.success(items(reviewRequested: [prA])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: nil)))
        let service = PollingService(client: client)

        _ = await service.tick()
        let failed = await service.tick()
        let recovered = await service.tick()

        XCTAssertEqual(failed, .failed(.network))
        XCTAssertEqual(
            recovered,
            .updated(TestData.snapshot(reviewRequested: [prA]), [.newReviewRequest(prA)]),
            "復帰後は失敗前のスナップショットとの差分でイベントが出る"
        )
    }

    func testUnauthorizedRefreshesTokenAndRetriesOnce() async {
        let client = MockClient()
        await client.enqueueItems(.failure(GitHubClientError.unauthorized))
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: nil)))
        let refreshes = Counter()
        let service = PollingService(client: client, refreshToken: { await refreshes.bump() })

        let outcome = await service.tick()

        XCTAssertEqual(outcome, .updated(TestData.snapshot(), []))
        let refreshCount = await refreshes.count
        XCTAssertEqual(refreshCount, 1)
        let itemsCalls = await client.itemsCallCount
        XCTAssertEqual(itemsCalls, 2)
    }

    func testUnauthorizedTwiceFailsWithAuth() async {
        let client = MockClient()
        await client.enqueueItems(.failure(GitHubClientError.unauthorized))
        await client.enqueueItems(.failure(GitHubClientError.unauthorized))
        let refreshes = Counter()
        let service = PollingService(client: client, refreshToken: { await refreshes.bump() })

        let outcome = await service.tick()

        XCTAssertEqual(outcome, .failed(.auth))
        let refreshCount = await refreshes.count
        XCTAssertEqual(refreshCount, 1, "リトライは1回だけ")
    }

    func testRateLimitDefersApiCallsUntilReset() async {
        let t0 = Date(timeIntervalSince1970: 1_780_000_000)
        let resetAt = t0.addingTimeInterval(100)
        let clock = MutableClock(t0)
        let client = MockClient()
        await client.enqueueItems(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: nil)))
        let service = PollingService(client: client, now: { clock.now })

        let limited = await service.tick()
        XCTAssertEqual(limited, .failed(.rateLimited(until: resetAt)))

        clock.advance(to: t0.addingTimeInterval(10))
        let deferred = await service.tick()
        XCTAssertEqual(deferred, .failed(.rateLimited(until: resetAt)))
        let callsWhileDeferred = await client.itemsCallCount
        XCTAssertEqual(callsWhileDeferred, 1, "reset前のtickはAPIを呼ばない")

        clock.advance(to: t0.addingTimeInterval(200))
        let resumed = await service.tick()
        XCTAssertEqual(resumed, .updated(TestData.snapshot(), []))
    }

    func testEffectiveIntervalRespectsServerPollInterval() async {
        let client = MockClient()
        await client.enqueueItems(.success(items()))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: 120)))
        let service = PollingService(client: client)

        _ = await service.tick()

        let withShortUser = await service.effectiveInterval(userInterval: 60)
        let withLongUser = await service.effectiveInterval(userInterval: 300)
        XCTAssertEqual(withShortUser, 120, "サーバ指定120秒 > ユーザー60秒")
        XCTAssertEqual(withLongUser, 300, "ユーザー300秒 > サーバ指定120秒")
    }
}

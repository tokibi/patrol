import Foundation
import XCTest
import Core

/// 結果列を差し替え可能な `GitHubFetching` モック。呼び出し回数と受信ヘッダを記録する。
actor MockClient: GitHubFetching {
    private var sectionsResults: [Result<[SectionFetchResult], any Error>] = []
    private var notificationsResults: [Result<NotificationsResult, any Error>] = []
    private var commentResults: [URL: Result<CommentExcerpt, any Error>] = [:]
    private(set) var sectionsCallCount = 0
    private(set) var receivedIfModifiedSince: [String?] = []
    private(set) var commentFetchCounts: [URL: Int] = [:]

    func enqueueSections(_ result: Result<[SectionFetchResult], any Error>) {
        sectionsResults.append(result)
    }

    func enqueueNotifications(_ result: Result<NotificationsResult, any Error>) {
        notificationsResults.append(result)
    }

    func stubComment(_ url: URL, result: Result<CommentExcerpt, any Error>) {
        commentResults[url] = result
    }

    func viewerLogin() async throws -> String { "tester" }

    func fetchSections(_ configs: [SectionConfig]) async throws -> [SectionFetchResult] {
        sectionsCallCount += 1
        return try sectionsResults.removeFirst().get()
    }

    func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult {
        receivedIfModifiedSince.append(ifModifiedSince)
        return try notificationsResults.removeFirst().get()
    }

    func fetchComment(url: URL) async throws -> CommentExcerpt {
        commentFetchCounts[url, default: 0] += 1
        guard let result = commentResults[url] else {
            throw GitHubClientError.http(status: 404)
        }
        return try result.get()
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

private func fetched(_ items: [WorkItem]) -> [SectionFetchResult] {
    [SectionFetchResult(items: items, errorMessage: nil)]
}

private let noNotifications: NotificationsResult = .updated(items: [], lastModified: nil, pollInterval: nil)

final class PollingServiceTests: XCTestCase {
    private let sec = TestData.section()
    private var configs: [SectionConfig] { [sec] }

    private func emptySection() -> SectionSnapshot {
        TestData.sectionSnapshot(id: sec.id, items: [])
    }

    func testTwoSuccessfulTicksDetectDiffAndSendIfModifiedSince() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueSections(.success(fetched([prA])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: "LM2", pollInterval: nil)))
        let service = PollingService(client: client)

        let first = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        XCTAssertEqual(first, .updated(TestData.snapshot(sections: [emptySection()]), []))
        XCTAssertEqual(second, .updated(
            TestData.snapshot(sections: [TestData.sectionSnapshot(id: sec.id, items: [prA])]),
            [.newMatch(section: sec, item: prA)]
        ))
        let received = await client.receivedIfModifiedSince
        XCTAssertEqual(received, [nil, "LM1"])
    }

    func testNotModifiedKeepsPreviousNotificationsWithoutReNotifying() async {
        let notifX = TestData.notification(id: "X")
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [notifX], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        XCTAssertEqual(second, .updated(
            TestData.snapshot(sections: [emptySection()], notifications: [notifX]),
            []
        ))
    }

    func testSectionFetchFailureIsCompensatedFromPreviousSnapshot() async {
        let prM = WorkItem.pullRequest(TestData.pr(id: "M"))
        let client = MockClient()
        await client.enqueueSections(.success(fetched([prM])))
        await client.enqueueNotifications(.success(noNotifications))
        await client.enqueueSections(.success([SectionFetchResult(items: nil, errorMessage: "timeout")]))
        await client.enqueueNotifications(.success(noNotifications))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prM], "取得失敗は前回値で補完")
        XCTAssertEqual(snapshot.sections[0].errorMessage, "timeout")
        XCTAssertEqual(events, [])
    }

    func testQueryChangeSuppressesEventsForOneTick() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        let prY = WorkItem.pullRequest(TestData.pr(id: "Y"))
        var changed = sec
        changed.query = "is:open is:pr review-requested:@me label:need_review"

        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(noNotifications))
        await client.enqueueSections(.success(fetched([prX])))
        await client.enqueueNotifications(.success(noNotifications))
        await client.enqueueSections(.success(fetched([prX, prY])))
        await client.enqueueNotifications(.success(noNotifications))
        let service = PollingService(client: client)

        _ = await service.tick(configs: [sec])
        let afterChange = await service.tick(configs: [changed])
        let nextTick = await service.tick(configs: [changed])

        guard case let .updated(snapshot, events) = afterChange else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prX], "変更直後も取得結果は表示される")
        XCTAssertEqual(events, [], "クエリ変更直後のtickは通知しない")

        guard case let .updated(_, nextEvents) = nextTick else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(nextEvents, [.newMatch(section: changed, item: prY)], "次のtickからは差分が出る")
    }

    func testFailedFirstFetchOfNewQueryDoesNotBecomeBaseline() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        let client = MockClient()
        // 新セクションの初回fetchがクエリ不正で失敗 → 成功した取得をbaselineにする
        await client.enqueueSections(.success([SectionFetchResult(items: nil, errorMessage: "invalid query")]))
        await client.enqueueNotifications(.success(noNotifications))
        await client.enqueueSections(.success(fetched([prX])))
        await client.enqueueNotifications(.success(noNotifications))
        let service = PollingService(client: client)

        let first = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        guard case let .updated(firstSnapshot, firstEvents) = first else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(firstSnapshot.sections[0].items, [])
        XCTAssertEqual(firstSnapshot.sections[0].errorMessage, "invalid query")
        XCTAssertEqual(firstEvents, [])

        guard case let .updated(_, secondEvents) = second else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(secondEvents, [], "失敗後の初回成功はbaseline(通知しない)")
    }

    func testNetworkErrorKeepsSnapshotAndDiffsAgainstPreFailureState() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(noNotifications))
        await client.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        await client.enqueueSections(.success(fetched([prA])))
        await client.enqueueNotifications(.success(noNotifications))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)
        let failed = await service.tick(configs: configs)
        let recovered = await service.tick(configs: configs)

        XCTAssertEqual(failed, .failed(.network))
        guard case let .updated(_, events) = recovered else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(events, [.newMatch(section: sec, item: prA)], "復帰後は失敗前との差分でイベントが出る")
    }

    func testUnauthorizedRefreshesTokenAndRetriesOnce() async {
        let client = MockClient()
        await client.enqueueSections(.failure(GitHubClientError.unauthorized))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(noNotifications))
        let refreshes = Counter()
        let service = PollingService(client: client, refreshToken: { await refreshes.bump() })

        let outcome = await service.tick(configs: configs)

        XCTAssertEqual(outcome, .updated(TestData.snapshot(sections: [emptySection()]), []))
        let refreshCount = await refreshes.count
        XCTAssertEqual(refreshCount, 1)
        let calls = await client.sectionsCallCount
        XCTAssertEqual(calls, 2)
    }

    func testUnauthorizedTwiceFailsWithAuth() async {
        let client = MockClient()
        await client.enqueueSections(.failure(GitHubClientError.unauthorized))
        await client.enqueueSections(.failure(GitHubClientError.unauthorized))
        let refreshes = Counter()
        let service = PollingService(client: client, refreshToken: { await refreshes.bump() })

        let outcome = await service.tick(configs: configs)

        XCTAssertEqual(outcome, .failed(.auth))
        let refreshCount = await refreshes.count
        XCTAssertEqual(refreshCount, 1, "リトライは1回だけ")
    }

    func testRateLimitDefersApiCallsUntilReset() async {
        let t0 = Date(timeIntervalSince1970: 1_780_000_000)
        let resetAt = t0.addingTimeInterval(100)
        let clock = MutableClock(t0)
        let client = MockClient()
        await client.enqueueSections(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(noNotifications))
        let service = PollingService(client: client, now: { clock.now })

        let limited = await service.tick(configs: configs)
        XCTAssertEqual(limited, .failed(.rateLimited(until: resetAt)))

        clock.advance(to: t0.addingTimeInterval(10))
        let deferred = await service.tick(configs: configs)
        XCTAssertEqual(deferred, .failed(.rateLimited(until: resetAt)))
        let callsWhileDeferred = await client.sectionsCallCount
        XCTAssertEqual(callsWhileDeferred, 1, "reset前のtickはAPIを呼ばない")

        clock.advance(to: t0.addingTimeInterval(200))
        let resumed = await service.tick(configs: configs)
        XCTAssertEqual(resumed, .updated(TestData.snapshot(sections: [emptySection()]), []))
    }

    func testEnrichesNotificationsWithCachedCommentExcerpts() async {
        let commentURL = URL(string: "https://api.github.com/repos/o/r/issues/comments/999")!
        let notif = TestData.notification(id: "X", latestCommentURL: commentURL)
        let client = MockClient()
        await client.stubComment(commentURL, result: .success(CommentExcerpt(
            author: "alice",
            body: "LGTM!",
            htmlURL: URL(string: "https://github.com/o/r/pull/12#issuecomment-999")
        )))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [notif], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = PollingService(client: client)

        let first = await service.tick(configs: configs)
        _ = await service.tick(configs: configs)

        guard case let .updated(snapshot, _) = first else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(snapshot.notifications[0].commentAuthor, "alice")
        XCTAssertEqual(snapshot.notifications[0].commentExcerpt, "LGTM!")
        XCTAssertEqual(
            snapshot.notifications[0].commentWebURL,
            URL(string: "https://github.com/o/r/pull/12#issuecomment-999"),
            "コメントアンカー付きのWeb URLが充填される"
        )
        let fetchCount = await client.commentFetchCounts[commentURL]
        XCTAssertEqual(fetchCount, 1, "同じコメントURLはキャッシュされ再取得しない")
    }

    func testFailedCommentFetchIsNotRetried() async {
        let commentURL = URL(string: "https://api.github.com/repos/o/r/issues/comments/404")!
        let notif = TestData.notification(id: "X", latestCommentURL: commentURL)
        let client = MockClient()
        await client.stubComment(commentURL, result: .failure(GitHubClientError.http(status: 404)))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [notif], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = PollingService(client: client)

        let first = await service.tick(configs: configs)
        _ = await service.tick(configs: configs)

        guard case let .updated(snapshot, _) = first else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertNil(snapshot.notifications[0].commentExcerpt, "取得失敗は従来表示のまま")
        let fetchCount = await client.commentFetchCounts[commentURL]
        XCTAssertEqual(fetchCount, 1, "失敗したURLはリトライしない")
    }

    func testMarkNotificationsReadRemovesLocallyAndForcesFullRefetch() async {
        let n1 = TestData.notification(id: "N1")
        let n2 = TestData.notification(id: "N2")
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [n1, n2], lastModified: "LM1", pollInterval: nil)))
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)
        await service.markNotificationsRead([n1.id])
        let second = await service.tick(configs: configs)

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(snapshot.notifications, [n2], "既読分は304の前回値補完でも復活しない")
        XCTAssertEqual(events, [])
        let received = await client.receivedIfModifiedSince
        XCTAssertEqual(received, [nil, nil], "既読化後はIf-Modified-Sinceをリセットしてサーバ状態と同期する")
    }

    func testEffectiveIntervalRespectsServerPollInterval() async {
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: 120)))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)

        let withShortUser = await service.effectiveInterval(userInterval: 60)
        let withLongUser = await service.effectiveInterval(userInterval: 300)
        XCTAssertEqual(withShortUser, 120)
        XCTAssertEqual(withLongUser, 300)
    }
}

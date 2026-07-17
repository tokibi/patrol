import Foundation
import XCTest
import Core

/// 結果列を差し替え可能な `GitHubFetching` モック。呼び出し回数と受信ヘッダを記録する。
actor MockClient: GitHubFetching {
    private var sectionsResults: [Result<[SectionFetchResult], any Error>] = []
    private var notificationsResults: [Result<NotificationsResult, any Error>] = []
    private var commentResults: [URL: Result<CommentExcerpt, any Error>] = [:]
    private(set) var sectionsCallCount = 0
    private(set) var receivedSectionConfigs: [[SectionConfig]] = []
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
        receivedSectionConfigs.append(configs)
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

/// 同期クロージャ(clientFor等)から呼べるスレッドセーフなカウンタ。
final class SyncCounter: @unchecked Sendable {
    private let lock = NSLock()
    private var value = 0

    func bump() { lock.withLock { value += 1 } }
    var count: Int { lock.withLock { value } }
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

    func testNextTickDelayRespectsServerPollInterval() async {
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: 120)))
        let service = PollingService(client: client, now: { t0 })

        _ = await service.tick(configs: configs)

        let delay = await service.nextTickDelay()
        XCTAssertEqual(delay, 120, "X-Poll-Interval(120)がホスト間隔(60)より大きいときはそちらを使う")
    }

    func testNextTickDelayHasAFloorWhenOverdue() async {
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        let clock = MutableClock(t0)
        let client = MockClient()
        await client.enqueueSections(.success(fetched([])))
        await client.enqueueNotifications(.success(noNotifications))
        let service = PollingService(client: client, now: { clock.now })

        _ = await service.tick(configs: configs)
        clock.advance(to: t0.addingTimeInterval(500))

        let delay = await service.nextTickDelay()
        XCTAssertEqual(delay, 1, "期限超過でも最低1秒は待つ(ビジーループ防止)")
    }
}

/// リフレッシュ対象のhostnameを記録するモック。
actor HostnameRecorder {
    private(set) var hostnames: [String] = []
    func record(_ hostname: String) { hostnames.append(hostname) }
}

final class MultiHostPollingServiceTests: XCTestCase {
    private let ghesHost = GitHubHost(
        id: UUID(uuidString: "BBBBBBBB-0000-4000-8000-000000000001")!,
        hostname: "ghes.example.com"
    )
    private var hosts: [GitHubHost] { [.dotCom, ghesHost] }

    private let comSection = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-000000000010")!,
        name: "github.com側"
    )
    private var ghesSection: SectionConfig {
        TestData.section(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000020")!,
            name: "GHES側",
            hostID: ghesHost.id
        )
    }
    private var configs: [SectionConfig] { [comSection, ghesSection] }

    private func makeService(
        dotCom: MockClient,
        ghes: MockClient,
        refreshToken: @escaping @Sendable (String) async throws -> Void = { _ in },
        now: @escaping @Sendable () -> Date = { Date() }
    ) -> PollingService {
        let ghesID = ghesHost.id
        return PollingService(
            clientFor: { host in host.id == ghesID ? ghes : dotCom },
            refreshToken: refreshToken,
            now: now
        )
    }

    func testGroupsConfigsByHostAndMergesInConfigOrder() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        XCTAssertEqual(outcome, .updated(TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: comSection.id, items: [prA]),
            TestData.sectionSnapshot(id: ghesSection.id, items: [prG]),
        ]), []))
        let comConfigs = await dotCom.receivedSectionConfigs
        XCTAssertEqual(comConfigs, [[comSection]], "github.comには自ホストのセクションだけ渡す")
        let ghesConfigs = await ghes.receivedSectionConfigs
        XCTAssertEqual(ghesConfigs, [[ghesSection]], "GHESには自ホストのセクションだけ渡す")
    }

    func testHostFailureIsIsolatedToItsSections() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await dotCom.enqueueSections(.success(fetched([prA, prB])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: configs, hosts: hosts)
        let second = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prA, prB], "無傷のホストは通常更新")
        XCTAssertEqual(snapshot.sections[1].items, [prG], "失敗ホストは前回値で補完")
        XCTAssertEqual(snapshot.sections[1].errorMessage, "接続エラー(ghes.example.com)")
        XCTAssertEqual(events, [.newMatch(section: comSection, item: prB)],
                       "失敗ホストのセクションからはイベントを出さない")
    }

    func testHostChangeSuppressesEventsForOneTick() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        let prY = WorkItem.pullRequest(TestData.pr(id: "Y"))
        let prZ = WorkItem.pullRequest(TestData.pr(id: "Z"))
        // クエリはそのままdotCom → GHESへ付け替える
        var moved = comSection
        moved.hostID = ghesHost.id

        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prX])))
        await ghes.enqueueSections(.success([]))
        for _ in 0..<2 {
            await dotCom.enqueueSections(.success([]))
            await dotCom.enqueueNotifications(.success(noNotifications))
        }
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success(fetched([prY])))
        await ghes.enqueueSections(.success(fetched([prY, prZ])))
        for _ in 0..<3 {
            await ghes.enqueueNotifications(.success(noNotifications))
        }
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comSection], hosts: hosts)
        let afterMove = await service.tick(configs: [moved], hosts: hosts)
        let nextTick = await service.tick(configs: [moved], hosts: hosts)

        guard case let .updated(snapshot, events) = afterMove else {
            XCTFail("expected .updated, got \(afterMove)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prY], "変更直後も新ホストの取得結果は表示される")
        XCTAssertEqual(events, [], "ホスト変更直後のtickは通知しない(クエリ変更と同じ扱い)")

        guard case let .updated(_, nextEvents) = nextTick else {
            XCTFail("expected .updated, got \(nextTick)")
            return
        }
        XCTAssertEqual(nextEvents, [.newMatch(section: moved, item: prZ)], "次のtickからは差分が出る")
    }

    func testHostChangeDoesNotShowOldHostItemsWhileNewHostFails() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        var moved = comSection
        moved.hostID = ghesHost.id

        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prX])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comSection], hosts: hosts)
        let afterMove = await service.tick(configs: [moved], hosts: hosts)

        guard case let .updated(snapshot, events) = afterMove else {
            XCTFail("expected .updated, got \(afterMove)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [], "旧ホストのアイテムを新ホストの前回値として見せない")
        XCTAssertEqual(snapshot.sections[0].errorMessage, "接続エラー(ghes.example.com)")
        XCTAssertEqual(events, [])
    }

    func testHostRoundTripThroughFailingHostDoesNotReplayEvents() async {
        // A(dotCom)→ B(失敗中)→ A と往復すると、B失敗中のtickで空になった
        // スナップショットが差分の基準になり、Aの全アイテムが「新規マッチ」扱いになる退行の防止
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        var moved = comSection
        moved.hostID = ghesHost.id

        let dotCom = MockClient()
        let ghes = MockClient()
        // tick1: dotComで[prA, prB]
        await dotCom.enqueueSections(.success(fetched([prA, prB])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        // tick2: GHESへ切替、GHESは失敗(セクションは空表示になる)
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        // tick3: dotComへ戻す。同じ[prA, prB]が返る
        await dotCom.enqueueSections(.success(fetched([prA, prB])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comSection], hosts: hosts)
        _ = await service.tick(configs: [moved], hosts: hosts)
        let back = await service.tick(configs: [comSection], hosts: hosts)

        guard case let .updated(snapshot, events) = back else {
            XCTFail("expected .updated, got \(back)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prA, prB])
        XCTAssertEqual(events, [], "元のホストに戻した直後のtickは通知しない(既存アイテムの再通知を防ぐ)")
    }

    func testRateLimitedHostIsSkippedUntilResetWhileOthersContinue() async {
        let t0 = Date(timeIntervalSince1970: 1_780_000_000)
        let resetAt = t0.addingTimeInterval(100)
        let clock = MutableClock(t0)
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<3 {
            await dotCom.enqueueSections(.success(fetched([])))
            await dotCom.enqueueNotifications(.success(noNotifications))
        }
        await ghes.enqueueSections(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        let first = await service.tick(configs: configs, hosts: hosts)
        guard case let .updated(firstSnapshot, _) = first else {
            XCTFail("expected .updated, got \(first)")
            return
        }
        XCTAssertEqual(firstSnapshot.sections[1].errorMessage, "レート制限中(ghes.example.com)")

        clock.advance(to: t0.addingTimeInterval(10))
        let deferred = await service.tick(configs: configs, hosts: hosts)
        guard case .updated = deferred else {
            XCTFail("expected .updated, got \(deferred)")
            return
        }
        let callsWhileDeferred = await ghes.sectionsCallCount
        XCTAssertEqual(callsWhileDeferred, 1, "reset前は該当ホストだけAPIを呼ばない")
        let dotComCalls = await dotCom.sectionsCallCount
        XCTAssertEqual(dotComCalls, 2, "他ホストはポーリング継続")

        clock.advance(to: t0.addingTimeInterval(200))
        let resumed = await service.tick(configs: configs, hosts: hosts)
        guard case let .updated(snapshot, _) = resumed else {
            XCTFail("expected .updated, got \(resumed)")
            return
        }
        XCTAssertEqual(snapshot.sections[1].items, [prG], "reset後は再取得する")
        XCTAssertNil(snapshot.sections[1].errorMessage)
    }

    func testTokenErrorIsTreatedAsHostAuthError() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        // GHES側は gh auth login --hostname 未実施 → トークン取得がTokenErrorで失敗する
        await ghes.enqueueSections(.failure(TokenError.notLoggedIn("no token")))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.sections[1].errorMessage, "認証エラー(ghes.example.com)",
                       "トークン取得失敗は認証エラーとして表示する")
        XCTAssertEqual(snapshot.sections[0].items, [prA], "他ホストは無傷")
    }

    func testAllHostsAuthFailedReturnsAuth() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueSections(.failure(GitHubClientError.unauthorized))
            await ghes.enqueueSections(.failure(GitHubClientError.unauthorized))
        }
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        XCTAssertEqual(outcome, .failed(.auth), "全ホストがauthのときだけポーリング停止につながるauthを返す")
    }

    func testMixedAuthAndTransientFailureDoesNotReturnAuth() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        // dotComは一時的なネットワーク断、GHESは未ログイン(恒常的なauth失敗)
        await dotCom.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        await ghes.enqueueSections(.failure(GitHubClientError.unauthorized))
        await ghes.enqueueSections(.failure(GitHubClientError.unauthorized))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        XCTAssertEqual(outcome, .failed(.network),
                       "一部ホストのauth失敗でポーリングを恒久停止しない(dotComは次のtickで回復し得る)")
    }

    func testAllHostsRateLimitedReturnsEarliestReset() async {
        let t0 = Date(timeIntervalSince1970: 1_780_000_000)
        let earlyReset = t0.addingTimeInterval(60)
        let lateReset = t0.addingTimeInterval(600)
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.failure(GitHubClientError.rateLimited(resetAt: lateReset)))
        await ghes.enqueueSections(.failure(GitHubClientError.rateLimited(resetAt: earlyReset)))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { t0 })

        let outcome = await service.tick(configs: configs, hosts: hosts)

        XCTAssertEqual(outcome, .failed(.rateLimited(until: earlyReset)),
                       "最も早いresetを返す(その時点でどれかのホストが再開できる)")
    }

    func testDeferredHostPlusFreshFailureFailsTickWithoutLosingBaseline() async {
        let t0 = Date(timeIntervalSince1970: 1_780_000_000)
        let resetAt = t0.addingTimeInterval(100)
        let clock = MutableClock(t0)
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        let dotCom = MockClient()
        let ghes = MockClient()
        // tick1: dotComは[prA]、GHESはレート制限
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        // tick2(GHESは猶予中でスキップ): dotComがネットワーク断 → tick全体の失敗
        await dotCom.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        // tick3(reset後): 両ホスト回復。dotComは[prA, prB]
        await dotCom.enqueueSections(.success(fetched([prA, prB])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: [comSection], hosts: hosts)
        clock.advance(to: t0.addingTimeInterval(10))
        let failed = await service.tick(configs: [comSection], hosts: hosts)
        clock.advance(to: t0.addingTimeInterval(200))
        let recovered = await service.tick(configs: [comSection], hosts: hosts)

        XCTAssertEqual(failed, .failed(.rateLimited(until: resetAt)),
                       "猶予中ホスト+新規失敗で取得ゼロならtick全体の失敗(auth以外を優先)")
        guard case let .updated(snapshot, events) = recovered else {
            XCTFail("expected .updated, got \(recovered)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prA, prB])
        XCTAssertEqual(events, [.newMatch(section: comSection, item: prB)],
                       "復帰後は失敗前のスナップショットとの差分だけ通知する")
    }

    func testUnauthorizedHostRefreshesTokenWithItsHostname() async {
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(GitHubClientError.unauthorized))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let recorder = HostnameRecorder()
        let service = makeService(dotCom: dotCom, ghes: ghes, refreshToken: { await recorder.record($0) })

        let outcome = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.sections[1].items, [prG], "401はリフレッシュ後に1回リトライ")
        let hostnames = await recorder.hostnames
        XCTAssertEqual(hostnames, ["ghes.example.com"], "リフレッシュは該当ホストのhostnameで行う")
    }

    // MARK: - ホスト障害の可視化(Task 40)

    func testHostFailureIsReportedAsHostIssue() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues, [
            HostIssue(hostID: ghesHost.id, hostname: "ghes.example.com", message: "接続エラー"),
        ], "失敗中のホストがスナップショットから分かる(サイドバー等の表示に使う。表示側がhostnameと合成する)")
    }

    func testRateLimitDeferralIsAlsoReportedAsHostIssue() async {
        let t0 = Date(timeIntervalSince1970: 1_780_000_000)
        let resetAt = t0.addingTimeInterval(100)
        let clock = MutableClock(t0)
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueSections(.success([]))
            await dotCom.enqueueNotifications(.success(noNotifications))
        }
        await ghes.enqueueSections(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: [], hosts: hosts)
        clock.advance(to: t0.addingTimeInterval(10))
        let deferred = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = deferred else {
            XCTFail("expected .updated, got \(deferred)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues.map(\.message), ["レート制限中"],
                       "API呼び出しをスキップしている間も障害として見える")
    }

    func testHostIssuesAreEmptyWhenAllHostsSucceed() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues, [])
    }

    // MARK: - 通知のマルチホスト統合(Task 36)

    func testMergesAndTagsNotificationsAcrossHostsSortedByUpdatedAt() async {
        let t = { (offset: TimeInterval) in Date(timeIntervalSince1970: 1_700_000_000 + offset) }
        let nCom = TestData.notification(id: "1", updatedAt: t(30))
        let nGhesOld = TestData.notification(id: "1", updatedAt: t(10))
        let nGhesNew = TestData.notification(id: "2", updatedAt: t(50))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [nCom], lastModified: "LMC", pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhesOld, nGhesNew], lastModified: "LMG", pollInterval: nil)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.notifications.map(\.updatedAt), [t(50), t(30), t(10)], "全ホスト統合でupdatedAt降順")
        XCTAssertEqual(snapshot.notifications.map(\.hostID), [ghesHost.id, GitHubHost.dotCom.id, ghesHost.id],
                       "取得元ホストが帰属される")
        XCTAssertEqual(Set(snapshot.notifications.map(\.id)).count, 3, "同じthread idでもホストが違えば別id")
    }

    func testHostFailureKeepsItsPreviousNotifications() async {
        let nCom1 = TestData.notification(id: "C1")
        let nCom2 = TestData.notification(id: "C2")
        let nGhes = TestData.notification(id: "G1")
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [nCom1], lastModified: "LMC1", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [nCom1, nCom2], lastModified: "LMC2", pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: "LMG1", pollInterval: nil)))
        await ghes.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [], hosts: hosts)
        let second = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(Set(snapshot.notifications.map(\.threadID)), ["C1", "C2", "G1"],
                       "失敗ホストの通知は前回分を維持し、他ホストは更新される")
        XCTAssertEqual(events, [.newNotification(nCom2)], "維持された通知は再通知しない")
    }

    func testConditionalNotificationRequestsArePerHost() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [], lastModified: "LMC1", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [], lastModified: "LMG1", pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [], hosts: hosts)
        _ = await service.tick(configs: [], hosts: hosts)

        let dotComReceived = await dotCom.receivedIfModifiedSince
        XCTAssertEqual(dotComReceived, [nil, "LMC1"], "Last-Modifiedはホスト別に管理する")
        let ghesReceived = await ghes.receivedIfModifiedSince
        XCTAssertEqual(ghesReceived, [nil, "LMG1"])
    }

    func testMarkReadResetsLastModifiedOnlyForAffectedHost() async {
        let nGhes = TestData.notification(id: "G1")
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [], lastModified: "LMC1", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: "LMG1", pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [], hosts: hosts)
        let taggedID = TestData.notification(id: "G1", hostID: ghesHost.id).id
        await service.markNotificationsRead([taggedID])
        _ = await service.tick(configs: [], hosts: hosts)

        let ghesReceived = await ghes.receivedIfModifiedSince
        XCTAssertEqual(ghesReceived, [nil, nil], "既読化したホストは全件取り直す")
        let dotComReceived = await dotCom.receivedIfModifiedSince
        XCTAssertEqual(dotComReceived, [nil, "LMC1"], "無関係なホストは条件付きリクエスト継続")
    }

    func testNextTickDelayUsesEarliestDueAcrossHosts() async {
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [], lastModified: nil, pollInterval: 300)))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { t0 })

        _ = await service.tick(configs: [], hosts: hosts)

        let delay = await service.nextTickDelay()
        XCTAssertEqual(delay, 60, "次の期限はホストごとの間隔(dotCom=60 / ghes=max(60, server 300))の最小")
    }

    // MARK: - ホスト別スケジューリング(Phase 12)

    /// pollInterval 300のGHESホスト。スキップされるべきホストが誤ってfetchされると
    /// MockClientの空キューでクラッシュするため、enqueue漏れがそのままガードになる
    private var slowGhes: GitHubHost {
        var host = ghesHost
        host.pollInterval = 300
        return host
    }

    private let t0 = Date(timeIntervalSince1970: 1_800_000_000)

    func testPerHostIntervalSkipsHostsBeforeTheirDue() async {
        let clock = MutableClock(t0)
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await dotCom.enqueueSections(.success(fetched([])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        let delay = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        let second = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        XCTAssertEqual(delay, 60)
        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.sections[1].items, [prG], "期限前のホストは前回値を保持する")
        XCTAssertNil(snapshot.sections[1].errorMessage, "スキップはエラーではない")
        XCTAssertEqual(snapshot.hostIssues, [], "スキップは障害ではない")
        XCTAssertEqual(events, [], "スキップからイベントは出ない")
        let ghesCalls = await ghes.sectionsCallCount
        XCTAssertEqual(ghesCalls, 1, "期限前のホストはAPIを呼ばない")
        let dotComCalls = await dotCom.sectionsCallCount
        XCTAssertEqual(dotComCalls, 2)
    }

    func testSkippedHostResumesWithCorrectDiff() async {
        let clock = MutableClock(t0)
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let prH = WorkItem.pullRequest(TestData.pr(id: "H"))
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<3 {
            await dotCom.enqueueSections(.success(fetched([])))
            await dotCom.enqueueNotifications(.success(noNotifications))
        }
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success(fetched([prG, prH])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        // 計画(t0+120起床、dotComのみ)を追い越して期限まで進めても、期限到来ルールで取得される
        clock.advance(to: t0.addingTimeInterval(300))
        let resumed = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        guard case let .updated(snapshot, events) = resumed else {
            XCTFail("expected .updated, got \(resumed)")
            return
        }
        XCTAssertEqual(snapshot.sections[1].items, [prG, prH])
        XCTAssertEqual(events, [.newMatch(section: ghesSection, item: prH)],
                       "スキップを挟んでもベースラインが保たれ、新規分だけがイベントになる")
    }

    func testDueHostFailureWithHealthySkippedHostStaysUpdated() async {
        let clock = MutableClock(t0)
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await dotCom.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        let second = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        guard case let .updated(snapshot, events) = second else {
            XCTFail("期限が来たホストの失敗だけでtick全体を失敗にしない: \(second)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prA], "失敗ホストは前回値で補完")
        XCTAssertEqual(snapshot.sections[0].errorMessage, "接続エラー(github.com)")
        XCTAssertEqual(snapshot.sections[1].items, [prG], "スキップ中の健全ホストはそのまま")
        XCTAssertEqual(snapshot.hostIssues, [
            HostIssue(hostID: GitHubHost.dotCom.id, hostname: "github.com", message: "接続エラー"),
        ])
        XCTAssertEqual(events, [])
    }

    func testSkippedFailingHostKeepsIssueVisible() async {
        let clock = MutableClock(t0)
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueSections(.success(fetched([])))
            await dotCom.enqueueNotifications(.success(noNotifications))
        }
        await ghes.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        let second = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        guard case let .updated(snapshot, _) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues, [
            HostIssue(hostID: slowGhes.id, hostname: "ghes.example.com", message: "接続エラー"),
        ], "期限待ちでスキップ中も直近の障害は見え続ける")
        XCTAssertEqual(snapshot.sections[1].errorMessage, "接続エラー(ghes.example.com)")
    }

    func testInvalidateScheduleForcesAllHostsNextTick() async {
        let clock = MutableClock(t0)
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueSections(.success(fetched([])))
            await dotCom.enqueueNotifications(.success(noNotifications))
            await ghes.enqueueSections(.success(fetched([])))
            await ghes.enqueueNotifications(.success(noNotifications))
        }
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        await service.invalidateSchedule()
        clock.advance(to: t0.addingTimeInterval(1))
        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        let ghesCalls = await ghes.sectionsCallCount
        XCTAssertEqual(ghesCalls, 2, "強制更新は期限前のホストも取得する")
        let dotComCalls = await dotCom.sectionsCallCount
        XCTAssertEqual(dotComCalls, 2)
    }

    func testAllHostsSkippedTickKeepsPreviousData() async {
        let clock = MutableClock(t0)
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success(fetched([prG])))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        // 計画対象(dotCom)がホスト一覧から消え、残りは期限前 → 全ホストスキップ
        let outcome = await service.tick(configs: [ghesSection], hosts: [slowGhes])

        guard case let .updated(snapshot, events) = outcome else {
            XCTFail("全ホストスキップは失敗ではない: \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.sections, [TestData.sectionSnapshot(id: ghesSection.id, items: [prG])])
        XCTAssertEqual(events, [])
    }

    func testEnrichUsesTheNotificationsOwnHostClient() async {
        let commentURL = URL(string: "https://ghes.example.com/api/v3/repos/o/r/issues/comments/1")!
        let nGhes = TestData.notification(id: "G1", latestCommentURL: commentURL)
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: nil, pollInterval: nil)))
        await ghes.stubComment(commentURL, result: .success(CommentExcerpt(author: "bob", body: "done")))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.notifications[0].commentAuthor, "bob", "コメント抜粋は帰属ホストのクライアントで取得")
        let ghesFetches = await ghes.commentFetchCounts[commentURL]
        XCTAssertEqual(ghesFetches, 1)
        let dotComFetches = await dotCom.commentFetchCounts[commentURL]
        XCTAssertNil(dotComFetches, "他ホストのクライアントでは取得しない")
    }

    func testNotModifiedHostRetainsItsCommentCacheWhileOthersUpdate() async {
        let commentURL = URL(string: "https://ghes.example.com/api/v3/repos/o/r/issues/comments/1")!
        let nGhes = TestData.notification(id: "G1", latestCommentURL: commentURL)
        let dotCom = MockClient()
        let ghes = MockClient()
        await ghes.stubComment(commentURL, result: .success(CommentExcerpt(author: "bob", body: "done")))
        // tick1: GHESが通知+コメント取得。tick2: GHESは304、dotComは更新(enrichが走る)。
        // tick3: GHESが同じ通知を再送 → キャッシュが残っていれば再取得しない
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [], lastModified: "LMC1", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [], lastModified: "LMC2", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: "LMG1", pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: "LMG3", pollInterval: nil)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [], hosts: hosts)
        _ = await service.tick(configs: [], hosts: hosts)
        let third = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = third else {
            XCTFail("expected .updated, got \(third)")
            return
        }
        XCTAssertEqual(snapshot.notifications[0].commentExcerpt, "done", "抜粋は表示され続ける")
        let fetchCount = await ghes.commentFetchCounts[commentURL]
        XCTAssertEqual(fetchCount, 1, "304中のホストのキャッシュは他ホストの更新で消えない(再取得しない)")
    }

    func testSectionWithUnknownHostShowsErrorWithoutBreakingOthers() async {
        let orphan = TestData.section(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000030")!,
            name: "消えたホスト",
            hostID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000001")!
        )
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [comSection, orphan], hosts: [.dotCom])

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prA])
        XCTAssertEqual(snapshot.sections[1].items, [])
        XCTAssertEqual(snapshot.sections[1].errorMessage, "ホストが見つかりません")
    }

    // MARK: - 状態管理の硬化

    func testNotificationOrderIsDeterministicForEqualUpdatedAt() async {
        let t = Date(timeIntervalSince1970: 1_700_000_000)
        let nCom = TestData.notification(id: "1", updatedAt: t)
        let nGhes = TestData.notification(id: "1", hostID: ghesHost.id, updatedAt: t)
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [nCom], lastModified: "LMC1", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: "LMG1", pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let first = await service.tick(configs: [], hosts: hosts)
        let second = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(firstSnapshot, _) = first,
              case let .updated(secondSnapshot, _) = second else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(firstSnapshot.notifications.map(\.id), [nCom.id, nGhes.id].sorted(),
                       "updatedAt同値はid順で安定させる")
        XCTAssertEqual(firstSnapshot.notifications.map(\.id), secondSnapshot.notifications.map(\.id),
                       "tickをまたいで順序が揺れない(無用なUI更新を防ぐ)")
    }

    func testRemovedHostsNotificationsAndStateAreDropped() async {
        let nCom = TestData.notification(id: "C1")
        let nGhes = TestData.notification(id: "G1", hostID: ghesHost.id)
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.updated(items: [nCom], lastModified: "LMC1", pollInterval: nil)))
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(.notModified(pollInterval: nil)))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [nGhes], lastModified: "LMG1", pollInterval: 300)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [], hosts: hosts)
        let second = await service.tick(configs: [], hosts: [.dotCom])

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.notifications, [nCom], "削除したホストの通知はスナップショットから消える")
        XCTAssertEqual(snapshot.hostIssues, [], "削除したホストは障害としても残らない")
        XCTAssertEqual(events, [])
        let delay = await service.nextTickDelay()
        XCTAssertEqual(delay, 60, accuracy: 1, "削除したホストのX-Poll-Interval(300)に引きずられない")
    }

    func testMismatchedSectionResultCountFallsBackToPreviousItems() async {
        let c1 = TestData.section(id: UUID(uuidString: "00000000-0000-0000-0000-000000000040")!, name: "A")
        let c2 = TestData.section(id: UUID(uuidString: "00000000-0000-0000-0000-000000000050")!, name: "B")
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        let prC = WorkItem.pullRequest(TestData.pr(id: "C"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([
            SectionFetchResult(items: [prA], errorMessage: nil),
            SectionFetchResult(items: [prB], errorMessage: nil),
        ]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        // 2tick目は契約違反(2セクションに対して結果1件)を返す
        await dotCom.enqueueSections(.success([SectionFetchResult(items: [prC], errorMessage: nil)]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [c1, c2], hosts: [.dotCom])
        let second = await service.tick(configs: [c1, c2], hosts: [.dotCom])

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [prA], "件数不一致は誤帰属せず前回値で補完")
        XCTAssertEqual(snapshot.sections[1].items, [prB])
        XCTAssertEqual(events, [])
    }

    func testClientIsCreatedOncePerHostAcrossTicks() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueSections(.success([]))
            await dotCom.enqueueNotifications(.success(noNotifications))
            await ghes.enqueueSections(.success([]))
            await ghes.enqueueNotifications(.success(noNotifications))
        }
        let created = SyncCounter()
        let ghesID = ghesHost.id
        let service = PollingService(clientFor: { host in
            created.bump()
            return host.id == ghesID ? ghes : dotCom
        })

        _ = await service.tick(configs: [], hosts: hosts)
        _ = await service.tick(configs: [], hosts: hosts)

        XCTAssertEqual(created.count, 2, "クライアントはホストごとに1回だけ生成してキャッシュする")
    }

    func testHostIssuesAreSortedByHostname() async {
        let hostB = GitHubHost(
            id: UUID(uuidString: "DDDDDDDD-0000-4000-8000-000000000001")!,
            hostname: "b.example.com"
        )
        let hostA = GitHubHost(
            id: UUID(uuidString: "EEEEEEEE-0000-4000-8000-000000000001")!,
            hostname: "a.example.com"
        )
        let dotCom = MockClient()
        let clientA = MockClient()
        let clientB = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await clientA.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        await clientB.enqueueSections(.failure(URLError(.notConnectedToInternet)))
        let service = PollingService(clientFor: { host in
            switch host.id {
            case hostA.id: clientA
            case hostB.id: clientB
            default: dotCom
            }
        })

        let outcome = await service.tick(configs: [], hosts: [.dotCom, hostB, hostA])

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues.map(\.hostname), ["a.example.com", "b.example.com"],
                       "hostIssuesはhostname順(辞書順の揺れでUIが動かないように)")
    }

    func testExplicitDotComHostIDBehavesLikeNil() async {
        let explicit = TestData.section(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000060")!,
            name: "明示的dotCom",
            hostID: GitHubHost.dotCom.id
        )
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([
            SectionFetchResult(items: [], errorMessage: nil),
            SectionFetchResult(items: [], errorMessage: nil),
        ]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(noNotifications))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comSection, explicit], hosts: hosts)

        let received = await dotCom.receivedSectionConfigs
        XCTAssertEqual(received, [[comSection, explicit]], "hostID未設定と明示的なdotCom指定は同じバッチになる")
    }

    func testRefreshTokenFailureAfter401IsHostAuthError() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success(fetched([prA])))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.failure(GitHubClientError.unauthorized))
        let service = makeService(
            dotCom: dotCom,
            ghes: ghes,
            refreshToken: { _ in throw TokenError.notLoggedIn("no token") }
        )

        let outcome = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.sections[1].errorMessage, "認証エラー(ghes.example.com)",
                       "リフレッシュ自体の失敗も該当ホストの認証エラーに閉じる")
        XCTAssertEqual(snapshot.sections[0].items, [prA], "他ホストは無傷")
        let ghesCalls = await ghes.sectionsCallCount
        XCTAssertEqual(ghesCalls, 1, "リフレッシュ失敗後はリトライしない")
    }

    func testEmptyHostListShowsSectionErrorsWithoutCrashing() async {
        let service = makeService(dotCom: MockClient(), ghes: MockClient())

        let outcome = await service.tick(configs: [comSection], hosts: [])

        guard case let .updated(snapshot, events) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.sections[0].items, [])
        XCTAssertEqual(snapshot.sections[0].errorMessage, "ホストが見つかりません")
        XCTAssertEqual(snapshot.notifications, [])
        XCTAssertEqual(events, [])
    }

    func testAssignedHostPreservesAllNotificationFields() async {
        // assigned(to:)は手書きのフィールドコピー。フィールド追加時の欠落をここで検出する
        let full = NotificationItem(
            threadID: "T1",
            title: "全フィールド",
            repository: "o/r",
            reason: "mention",
            updatedAt: Date(timeIntervalSince1970: 1_700_000_000),
            webURL: URL(string: "https://ghes.example.com/o/r/pull/1"),
            latestCommentURL: URL(string: "https://ghes.example.com/api/v3/repos/o/r/issues/comments/9"),
            commentAuthor: "alice",
            commentExcerpt: "hi",
            commentWebURL: URL(string: "https://ghes.example.com/o/r/pull/1#issuecomment-9")
        )
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueSections(.success([]))
        await dotCom.enqueueNotifications(.success(noNotifications))
        await ghes.enqueueSections(.success([]))
        await ghes.enqueueNotifications(.success(.updated(items: [full], lastModified: nil, pollInterval: nil)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = outcome, let item = snapshot.notifications.first else {
            XCTFail("expected .updated with a notification, got \(outcome)")
            return
        }
        XCTAssertEqual(item.hostID, ghesHost.id, "取得元ホストが帰属される")
        XCTAssertEqual(item.threadID, full.threadID)
        XCTAssertEqual(item.title, full.title)
        XCTAssertEqual(item.repository, full.repository)
        XCTAssertEqual(item.reason, full.reason)
        XCTAssertEqual(item.updatedAt, full.updatedAt)
        XCTAssertEqual(item.webURL, full.webURL)
        XCTAssertEqual(item.latestCommentURL, full.latestCommentURL)
        XCTAssertEqual(item.commentAuthor, full.commentAuthor)
        XCTAssertEqual(item.commentExcerpt, full.commentExcerpt)
        XCTAssertEqual(item.commentWebURL, full.commentWebURL)
    }
}

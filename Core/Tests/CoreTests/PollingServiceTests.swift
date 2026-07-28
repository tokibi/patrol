import Foundation
import XCTest
import Core

/// 結果列を差し替え可能な `GitHubFetching` モック。呼び出し回数を記録する。
actor MockClient: GitHubFetching {
    private var queriesResults: [Result<[QueryFetchResult], any Error>] = []
    private(set) var queriesCallCount = 0
    private(set) var receivedQueryConfigs: [[QueryConfig]] = []

    func enqueueQueries(_ result: Result<[QueryFetchResult], any Error>) {
        queriesResults.append(result)
    }

    func viewerLogin() async throws -> String { "tester" }

    func fetchQueries(_ configs: [QueryConfig]) async throws -> [QueryFetchResult] {
        queriesCallCount += 1
        receivedQueryConfigs.append(configs)
        return try queriesResults.removeFirst().get()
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

private func fetched(_ items: [WorkItem]) -> [QueryFetchResult] {
    [QueryFetchResult(items: items, errorMessage: nil)]
}


final class PollingServiceTests: XCTestCase {
    private let sec = TestData.query()
    private var configs: [QueryConfig] { [sec] }

    private func emptyQuery() -> QuerySnapshot {
        TestData.querySnapshot(id: sec.id, items: [])
    }

    func testTwoSuccessfulTicksDetectDiff() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let client = MockClient()
        await client.enqueueQueries(.success(fetched([])))
        await client.enqueueQueries(.success(fetched([prA])))
        let service = PollingService(client: client)

        let first = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        XCTAssertEqual(first, .updated(TestData.snapshot(queries: [emptyQuery()]), []))
        XCTAssertEqual(second, .updated(
            TestData.snapshot(queries: [TestData.querySnapshot(id: sec.id, items: [prA])]),
            [.newMatch(query: sec, item: prA)]
        ))
    }

    func testQueryFetchFailureIsCompensatedFromPreviousSnapshot() async {
        let prM = WorkItem.pullRequest(TestData.pr(id: "M"))
        let client = MockClient()
        await client.enqueueQueries(.success(fetched([prM])))
        await client.enqueueQueries(.success([QueryFetchResult(items: nil, errorMessage: "timeout")]))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prM], "取得失敗は前回値で補完")
        XCTAssertEqual(snapshot.queries[0].errorMessage, "timeout")
        XCTAssertEqual(events, [])
    }

    func testQueryChangeSuppressesEventsForOneTick() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        let prY = WorkItem.pullRequest(TestData.pr(id: "Y"))
        var changed = sec
        changed.searchQuery = "is:open is:pr review-requested:@me label:need_review"

        let client = MockClient()
        await client.enqueueQueries(.success(fetched([])))
        await client.enqueueQueries(.success(fetched([prX])))
        await client.enqueueQueries(.success(fetched([prX, prY])))
        let service = PollingService(client: client)

        _ = await service.tick(configs: [sec])
        let afterChange = await service.tick(configs: [changed])
        let nextTick = await service.tick(configs: [changed])

        guard case let .updated(snapshot, events) = afterChange else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prX], "変更直後も取得結果は表示される")
        XCTAssertEqual(events, [], "検索式変更直後のtickは通知しない")

        guard case let .updated(_, nextEvents) = nextTick else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(nextEvents, [.newMatch(query: changed, item: prY)], "次のtickからは差分が出る")
    }

    func testFailedFirstFetchOfNewQueryDoesNotBecomeBaseline() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        let client = MockClient()
        // 新クエリの初回fetchが検索式不正で失敗 → 成功した取得をbaselineにする
        await client.enqueueQueries(.success([QueryFetchResult(items: nil, errorMessage: "invalid query")]))
        await client.enqueueQueries(.success(fetched([prX])))
        let service = PollingService(client: client)

        let first = await service.tick(configs: configs)
        let second = await service.tick(configs: configs)

        guard case let .updated(firstSnapshot, firstEvents) = first else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(firstSnapshot.queries[0].items, [])
        XCTAssertEqual(firstSnapshot.queries[0].errorMessage, "invalid query")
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
        await client.enqueueQueries(.success(fetched([])))
        await client.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        await client.enqueueQueries(.success(fetched([prA])))
        let service = PollingService(client: client)

        _ = await service.tick(configs: configs)
        let failed = await service.tick(configs: configs)
        let recovered = await service.tick(configs: configs)

        XCTAssertEqual(failed, .failed(.network))
        guard case let .updated(_, events) = recovered else {
            XCTFail("expected .updated")
            return
        }
        XCTAssertEqual(events, [.newMatch(query: sec, item: prA)], "復帰後は失敗前との差分でイベントが出る")
    }

    func testUnauthorizedRefreshesTokenAndRetriesOnce() async {
        let client = MockClient()
        await client.enqueueQueries(.failure(GitHubClientError.unauthorized))
        await client.enqueueQueries(.success(fetched([])))
        let refreshes = Counter()
        let service = PollingService(client: client, refreshToken: { await refreshes.bump() })

        let outcome = await service.tick(configs: configs)

        XCTAssertEqual(outcome, .updated(TestData.snapshot(queries: [emptyQuery()]), []))
        let refreshCount = await refreshes.count
        XCTAssertEqual(refreshCount, 1)
        let calls = await client.queriesCallCount
        XCTAssertEqual(calls, 2)
    }

    func testUnauthorizedTwiceFailsWithAuth() async {
        let client = MockClient()
        await client.enqueueQueries(.failure(GitHubClientError.unauthorized))
        await client.enqueueQueries(.failure(GitHubClientError.unauthorized))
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
        await client.enqueueQueries(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        await client.enqueueQueries(.success(fetched([])))
        let service = PollingService(client: client, now: { clock.now })

        let limited = await service.tick(configs: configs)
        XCTAssertEqual(limited, .failed(.rateLimited(until: resetAt)))

        clock.advance(to: t0.addingTimeInterval(10))
        let deferred = await service.tick(configs: configs)
        XCTAssertEqual(deferred, .failed(.rateLimited(until: resetAt)))
        let callsWhileDeferred = await client.queriesCallCount
        XCTAssertEqual(callsWhileDeferred, 1, "reset前のtickはAPIを呼ばない")

        clock.advance(to: t0.addingTimeInterval(200))
        let resumed = await service.tick(configs: configs)
        XCTAssertEqual(resumed, .updated(TestData.snapshot(queries: [emptyQuery()]), []))
    }

    func testNextTickDelayHasAFloorWhenOverdue() async {
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        let clock = MutableClock(t0)
        let client = MockClient()
        await client.enqueueQueries(.success(fetched([])))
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

    private let comQuery = TestData.query(
        id: UUID(uuidString: "00000000-0000-0000-0000-000000000010")!,
        name: "github.com側"
    )
    private var ghesQuery: QueryConfig {
        TestData.query(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000020")!,
            name: "GHES側",
            hostID: ghesHost.id
        )
    }
    private var configs: [QueryConfig] { [comQuery, ghesQuery] }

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
        await dotCom.enqueueQueries(.success(fetched([prA])))
        await ghes.enqueueQueries(.success(fetched([prG])))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        XCTAssertEqual(outcome, .updated(TestData.snapshot(queries: [
            TestData.querySnapshot(id: comQuery.id, items: [prA]),
            TestData.querySnapshot(id: ghesQuery.id, items: [prG]),
        ]), []))
        let comConfigs = await dotCom.receivedQueryConfigs
        XCTAssertEqual(comConfigs, [[comQuery]], "github.comには自ホストのクエリだけ渡す")
        let ghesConfigs = await ghes.receivedQueryConfigs
        XCTAssertEqual(ghesConfigs, [[ghesQuery]], "GHESには自ホストのクエリだけ渡す")
    }

    func testHostFailureIsIsolatedToItsQueries() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prA])))
        await dotCom.enqueueQueries(.success(fetched([prA, prB])))
        await ghes.enqueueQueries(.success(fetched([prG])))
        await ghes.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: configs, hosts: hosts)
        let second = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prA, prB], "無傷のホストは通常更新")
        XCTAssertEqual(snapshot.queries[1].items, [prG], "失敗ホストは前回値で補完")
        XCTAssertEqual(snapshot.queries[1].errorMessage, "接続エラー(ghes.example.com)")
        XCTAssertEqual(events, [.newMatch(query: comQuery, item: prB)],
                       "失敗ホストのクエリからはイベントを出さない")
    }

    func testHostChangeSuppressesEventsForOneTick() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        let prY = WorkItem.pullRequest(TestData.pr(id: "Y"))
        let prZ = WorkItem.pullRequest(TestData.pr(id: "Z"))
        // 検索式はそのままdotCom → GHESへ付け替える
        var moved = comQuery
        moved.hostID = ghesHost.id

        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prX])))
        await ghes.enqueueQueries(.success([]))
        for _ in 0..<2 {
            await dotCom.enqueueQueries(.success([]))
        }
        await ghes.enqueueQueries(.success(fetched([prY])))
        await ghes.enqueueQueries(.success(fetched([prY, prZ])))
        for _ in 0..<3 {
        }
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comQuery], hosts: hosts)
        let afterMove = await service.tick(configs: [moved], hosts: hosts)
        let nextTick = await service.tick(configs: [moved], hosts: hosts)

        guard case let .updated(snapshot, events) = afterMove else {
            XCTFail("expected .updated, got \(afterMove)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prY], "変更直後も新ホストの取得結果は表示される")
        XCTAssertEqual(events, [], "ホスト変更直後のtickは通知しない(検索式変更と同じ扱い)")

        guard case let .updated(_, nextEvents) = nextTick else {
            XCTFail("expected .updated, got \(nextTick)")
            return
        }
        XCTAssertEqual(nextEvents, [.newMatch(query: moved, item: prZ)], "次のtickからは差分が出る")
    }

    func testHostChangeDoesNotShowOldHostItemsWhileNewHostFails() async {
        let prX = WorkItem.pullRequest(TestData.pr(id: "X"))
        var moved = comQuery
        moved.hostID = ghesHost.id

        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prX])))
        await dotCom.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comQuery], hosts: hosts)
        let afterMove = await service.tick(configs: [moved], hosts: hosts)

        guard case let .updated(snapshot, events) = afterMove else {
            XCTFail("expected .updated, got \(afterMove)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [], "旧ホストのアイテムを新ホストの前回値として見せない")
        XCTAssertEqual(snapshot.queries[0].errorMessage, "接続エラー(ghes.example.com)")
        XCTAssertEqual(events, [])
    }

    func testHostRoundTripThroughFailingHostDoesNotReplayEvents() async {
        // A(dotCom)→ B(失敗中)→ A と往復すると、B失敗中のtickで空になった
        // スナップショットが差分の基準になり、Aの全アイテムが「新規マッチ」扱いになる退行の防止
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        var moved = comQuery
        moved.hostID = ghesHost.id

        let dotCom = MockClient()
        let ghes = MockClient()
        // tick1: dotComで[prA, prB]
        await dotCom.enqueueQueries(.success(fetched([prA, prB])))
        await ghes.enqueueQueries(.success([]))
        // tick2: GHESへ切替、GHESは失敗(クエリは空表示になる)
        await dotCom.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        // tick3: dotComへ戻す。同じ[prA, prB]が返る
        await dotCom.enqueueQueries(.success(fetched([prA, prB])))
        await ghes.enqueueQueries(.success([]))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comQuery], hosts: hosts)
        _ = await service.tick(configs: [moved], hosts: hosts)
        let back = await service.tick(configs: [comQuery], hosts: hosts)

        guard case let .updated(snapshot, events) = back else {
            XCTFail("expected .updated, got \(back)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prA, prB])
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
            await dotCom.enqueueQueries(.success(fetched([])))
        }
        await ghes.enqueueQueries(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        await ghes.enqueueQueries(.success(fetched([prG])))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        let first = await service.tick(configs: configs, hosts: hosts)
        guard case let .updated(firstSnapshot, _) = first else {
            XCTFail("expected .updated, got \(first)")
            return
        }
        XCTAssertEqual(firstSnapshot.queries[1].errorMessage, "レート制限中(ghes.example.com)")

        clock.advance(to: t0.addingTimeInterval(10))
        let deferred = await service.tick(configs: configs, hosts: hosts)
        guard case .updated = deferred else {
            XCTFail("expected .updated, got \(deferred)")
            return
        }
        let callsWhileDeferred = await ghes.queriesCallCount
        XCTAssertEqual(callsWhileDeferred, 1, "reset前は該当ホストだけAPIを呼ばない")
        let dotComCalls = await dotCom.queriesCallCount
        XCTAssertEqual(dotComCalls, 2, "他ホストはポーリング継続")

        clock.advance(to: t0.addingTimeInterval(200))
        let resumed = await service.tick(configs: configs, hosts: hosts)
        guard case let .updated(snapshot, _) = resumed else {
            XCTFail("expected .updated, got \(resumed)")
            return
        }
        XCTAssertEqual(snapshot.queries[1].items, [prG], "reset後は再取得する")
        XCTAssertNil(snapshot.queries[1].errorMessage)
    }

    func testTokenErrorIsTreatedAsHostAuthError() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prA])))
        // GHES側は gh auth login --hostname 未実施 → トークン取得がTokenErrorで失敗する
        await ghes.enqueueQueries(.failure(TokenError.notLoggedIn("no token")))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.queries[1].errorMessage, "認証エラー(ghes.example.com)",
                       "トークン取得失敗は認証エラーとして表示する")
        XCTAssertEqual(snapshot.queries[0].items, [prA], "他ホストは無傷")
    }

    func testAllHostsAuthFailedReturnsAuth() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueQueries(.failure(GitHubClientError.unauthorized))
            await ghes.enqueueQueries(.failure(GitHubClientError.unauthorized))
        }
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: configs, hosts: hosts)

        XCTAssertEqual(outcome, .failed(.auth), "全ホストがauthのときだけポーリング停止につながるauthを返す")
    }

    func testMixedAuthAndTransientFailureDoesNotReturnAuth() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        // dotComは一時的なネットワーク断、GHESは未ログイン(恒常的なauth失敗)
        await dotCom.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        await ghes.enqueueQueries(.failure(GitHubClientError.unauthorized))
        await ghes.enqueueQueries(.failure(GitHubClientError.unauthorized))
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
        await dotCom.enqueueQueries(.failure(GitHubClientError.rateLimited(resetAt: lateReset)))
        await ghes.enqueueQueries(.failure(GitHubClientError.rateLimited(resetAt: earlyReset)))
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
        await dotCom.enqueueQueries(.success(fetched([prA])))
        await ghes.enqueueQueries(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
        // tick2(GHESは猶予中でスキップ): dotComがネットワーク断 → tick全体の失敗
        await dotCom.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        // tick3(reset後): 両ホスト回復。dotComは[prA, prB]
        await dotCom.enqueueQueries(.success(fetched([prA, prB])))
        await ghes.enqueueQueries(.success([]))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: [comQuery], hosts: hosts)
        clock.advance(to: t0.addingTimeInterval(10))
        let failed = await service.tick(configs: [comQuery], hosts: hosts)
        clock.advance(to: t0.addingTimeInterval(200))
        let recovered = await service.tick(configs: [comQuery], hosts: hosts)

        XCTAssertEqual(failed, .failed(.rateLimited(until: resetAt)),
                       "猶予中ホスト+新規失敗で取得ゼロならtick全体の失敗(auth以外を優先)")
        guard case let .updated(snapshot, events) = recovered else {
            XCTFail("expected .updated, got \(recovered)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prA, prB])
        XCTAssertEqual(events, [.newMatch(query: comQuery, item: prB)],
                       "復帰後は失敗前のスナップショットとの差分だけ通知する")
    }

    func testUnauthorizedHostRefreshesTokenWithItsHostname() async {
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([])))
        await ghes.enqueueQueries(.failure(GitHubClientError.unauthorized))
        await ghes.enqueueQueries(.success(fetched([prG])))
        let recorder = HostnameRecorder()
        let service = makeService(dotCom: dotCom, ghes: ghes, refreshToken: { await recorder.record($0) })

        let outcome = await service.tick(configs: configs, hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.queries[1].items, [prG], "401はリフレッシュ後に1回リトライ")
        let hostnames = await recorder.hostnames
        XCTAssertEqual(hostnames, ["ghes.example.com"], "リフレッシュは該当ホストのhostnameで行う")
    }

    // MARK: - ホスト障害の可視化(Task 40)

    func testHostFailureIsReportedAsHostIssue() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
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
            await dotCom.enqueueQueries(.success([]))
        }
        await ghes.enqueueQueries(.failure(GitHubClientError.rateLimited(resetAt: resetAt)))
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
        await dotCom.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.success([]))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [], hosts: hosts)

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues, [])
    }

    // MARK: - 通知のマルチホスト統合(Task 36)

    func testNextTickDelayUsesEarliestDueAcrossHosts() async {
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.success([]))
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
        await dotCom.enqueueQueries(.success(fetched([])))
        await dotCom.enqueueQueries(.success(fetched([])))
        await ghes.enqueueQueries(.success(fetched([prG])))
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
        XCTAssertEqual(snapshot.queries[1].items, [prG], "期限前のホストは前回値を保持する")
        XCTAssertNil(snapshot.queries[1].errorMessage, "スキップはエラーではない")
        XCTAssertEqual(snapshot.hostIssues, [], "スキップは障害ではない")
        XCTAssertEqual(events, [], "スキップからイベントは出ない")
        let ghesCalls = await ghes.queriesCallCount
        XCTAssertEqual(ghesCalls, 1, "期限前のホストはAPIを呼ばない")
        let dotComCalls = await dotCom.queriesCallCount
        XCTAssertEqual(dotComCalls, 2)
    }

    func testSkippedHostResumesWithCorrectDiff() async {
        let clock = MutableClock(t0)
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let prH = WorkItem.pullRequest(TestData.pr(id: "H"))
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<3 {
            await dotCom.enqueueQueries(.success(fetched([])))
        }
        await ghes.enqueueQueries(.success(fetched([prG])))
        await ghes.enqueueQueries(.success(fetched([prG, prH])))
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
        XCTAssertEqual(snapshot.queries[1].items, [prG, prH])
        XCTAssertEqual(events, [.newMatch(query: ghesQuery, item: prH)],
                       "スキップを挟んでもベースラインが保たれ、新規分だけがイベントになる")
    }

    func testDueHostFailureWithHealthySkippedHostStaysUpdated() async {
        let clock = MutableClock(t0)
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prA])))
        await dotCom.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        await ghes.enqueueQueries(.success(fetched([prG])))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        let second = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        guard case let .updated(snapshot, events) = second else {
            XCTFail("期限が来たホストの失敗だけでtick全体を失敗にしない: \(second)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prA], "失敗ホストは前回値で補完")
        XCTAssertEqual(snapshot.queries[0].errorMessage, "接続エラー(github.com)")
        XCTAssertEqual(snapshot.queries[1].items, [prG], "スキップ中の健全ホストはそのまま")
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
            await dotCom.enqueueQueries(.success(fetched([])))
        }
        await ghes.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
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
        XCTAssertEqual(snapshot.queries[1].errorMessage, "接続エラー(ghes.example.com)")
    }

    func testInvalidateScheduleForcesAllHostsNextTick() async {
        let clock = MutableClock(t0)
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueQueries(.success(fetched([])))
            await ghes.enqueueQueries(.success(fetched([])))
        }
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        await service.invalidateSchedule()
        clock.advance(to: t0.addingTimeInterval(1))
        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])

        let ghesCalls = await ghes.queriesCallCount
        XCTAssertEqual(ghesCalls, 2, "強制更新は期限前のホストも取得する")
        let dotComCalls = await dotCom.queriesCallCount
        XCTAssertEqual(dotComCalls, 2)
    }

    func testAllHostsSkippedTickKeepsPreviousData() async {
        let clock = MutableClock(t0)
        let prG = WorkItem.pullRequest(TestData.pr(id: "G"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([])))
        await ghes.enqueueQueries(.success(fetched([prG])))
        let service = makeService(dotCom: dotCom, ghes: ghes, now: { clock.now })

        _ = await service.tick(configs: configs, hosts: [.dotCom, slowGhes])
        _ = await service.nextTickDelay()
        clock.advance(to: t0.addingTimeInterval(60))
        // 計画対象(dotCom)がホスト一覧から消え、残りは期限前 → 全ホストスキップ
        let outcome = await service.tick(configs: [ghesQuery], hosts: [slowGhes])

        guard case let .updated(snapshot, events) = outcome else {
            XCTFail("全ホストスキップは失敗ではない: \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.queries, [TestData.querySnapshot(id: ghesQuery.id, items: [prG])])
        XCTAssertEqual(events, [])
    }

    func testQueryWithUnknownHostShowsErrorWithoutBreakingOthers() async {
        let orphan = TestData.query(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000030")!,
            name: "消えたホスト",
            hostID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000001")!
        )
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prA])))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        let outcome = await service.tick(configs: [comQuery, orphan], hosts: [.dotCom])

        guard case let .updated(snapshot, _) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prA])
        XCTAssertEqual(snapshot.queries[1].items, [])
        XCTAssertEqual(snapshot.queries[1].errorMessage, "ホストが見つかりません")
    }

    // MARK: - 状態管理の硬化

    func testRemovedHostsStateIsDropped() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success([]))
        await dotCom.enqueueQueries(.success([]))
        await ghes.enqueueQueries(.success([]))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [], hosts: hosts)
        let second = await service.tick(configs: [], hosts: [.dotCom])

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.hostIssues, [], "削除したホストは障害としても残らない")
        XCTAssertEqual(events, [])
        let delay = await service.nextTickDelay()
        XCTAssertEqual(delay, 60, accuracy: 1, "期限計算が削除したホストに引きずられない")
    }

    func testMismatchedQueryResultCountFallsBackToPreviousItems() async {
        let c1 = TestData.query(id: UUID(uuidString: "00000000-0000-0000-0000-000000000040")!, name: "A")
        let c2 = TestData.query(id: UUID(uuidString: "00000000-0000-0000-0000-000000000050")!, name: "B")
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let prB = WorkItem.pullRequest(TestData.pr(id: "B"))
        let prC = WorkItem.pullRequest(TestData.pr(id: "C"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success([
            QueryFetchResult(items: [prA], errorMessage: nil),
            QueryFetchResult(items: [prB], errorMessage: nil),
        ]))
        // 2tick目は契約違反(2クエリに対して結果1件)を返す
        await dotCom.enqueueQueries(.success([QueryFetchResult(items: [prC], errorMessage: nil)]))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [c1, c2], hosts: [.dotCom])
        let second = await service.tick(configs: [c1, c2], hosts: [.dotCom])

        guard case let .updated(snapshot, events) = second else {
            XCTFail("expected .updated, got \(second)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [prA], "件数不一致は誤帰属せず前回値で補完")
        XCTAssertEqual(snapshot.queries[1].items, [prB])
        XCTAssertEqual(events, [])
    }

    func testClientIsCreatedOncePerHostAcrossTicks() async {
        let dotCom = MockClient()
        let ghes = MockClient()
        for _ in 0..<2 {
            await dotCom.enqueueQueries(.success([]))
            await ghes.enqueueQueries(.success([]))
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
        await dotCom.enqueueQueries(.success([]))
        await clientA.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
        await clientB.enqueueQueries(.failure(URLError(.notConnectedToInternet)))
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
        let explicit = TestData.query(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000060")!,
            name: "明示的dotCom",
            hostID: GitHubHost.dotCom.id
        )
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success([
            QueryFetchResult(items: [], errorMessage: nil),
            QueryFetchResult(items: [], errorMessage: nil),
        ]))
        await ghes.enqueueQueries(.success([]))
        let service = makeService(dotCom: dotCom, ghes: ghes)

        _ = await service.tick(configs: [comQuery, explicit], hosts: hosts)

        let received = await dotCom.receivedQueryConfigs
        XCTAssertEqual(received, [[comQuery, explicit]], "hostID未設定と明示的なdotCom指定は同じバッチになる")
    }

    func testRefreshTokenFailureAfter401IsHostAuthError() async {
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let dotCom = MockClient()
        let ghes = MockClient()
        await dotCom.enqueueQueries(.success(fetched([prA])))
        await ghes.enqueueQueries(.failure(GitHubClientError.unauthorized))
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
        XCTAssertEqual(snapshot.queries[1].errorMessage, "認証エラー(ghes.example.com)",
                       "リフレッシュ自体の失敗も該当ホストの認証エラーに閉じる")
        XCTAssertEqual(snapshot.queries[0].items, [prA], "他ホストは無傷")
        let ghesCalls = await ghes.queriesCallCount
        XCTAssertEqual(ghesCalls, 1, "リフレッシュ失敗後はリトライしない")
    }

    func testEmptyHostListShowsQueryErrorsWithoutCrashing() async {
        let service = makeService(dotCom: MockClient(), ghes: MockClient())

        let outcome = await service.tick(configs: [comQuery], hosts: [])

        guard case let .updated(snapshot, events) = outcome else {
            XCTFail("expected .updated, got \(outcome)")
            return
        }
        XCTAssertEqual(snapshot.queries[0].items, [])
        XCTAssertEqual(snapshot.queries[0].errorMessage, "ホストが見つかりません")
        XCTAssertEqual(events, [])
    }

}

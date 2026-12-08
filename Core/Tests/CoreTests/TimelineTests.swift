import Foundation
import XCTest
import Core

final class TimelineEventTests: XCTestCase {
    private let date = Date(timeIntervalSince1970: 1_800_000_000)

    func testMakeFromNewMatchWithPullRequestBindsSourceQuery() {
        let query = TestData.query(name: "レビュー待ち")
        let pr = TestData.pr(id: "PR_9", title: "Add feature", repository: "octocat/hello", number: 42)

        let event = TimelineEvent.make(
            from: .newMatch(query: query, item: .pullRequest(pr)), at: date
        )

        XCTAssertEqual(event.kind, .newMatch)
        XCTAssertEqual(event.occurredAt, date)
        XCTAssertEqual(event.queryID, query.id, "発生元クエリのIDに紐付ける")
        XCTAssertEqual(event.title, "Add feature")
        XCTAssertEqual(event.repository, "octocat/hello")
        XCTAssertEqual(event.number, 42)
        XCTAssertEqual(event.url, pr.url)
        XCTAssertFalse(event.isArchived, "新規イベントは未読として作成する")
    }

    func testMakeFromNewMatchWithIssue() {
        let query = TestData.query()
        let issue = TestData.issue(id: "I_9", title: "Broken", repository: "octocat/hello", number: 7)

        let event = TimelineEvent.make(
            from: .newMatch(query: query, item: .issue(issue)), at: date
        )

        XCTAssertEqual(event.kind, .newMatch)
        XCTAssertEqual(event.queryID, query.id)
        XCTAssertEqual(event.title, "Broken")
        XCTAssertEqual(event.number, 7)
        XCTAssertEqual(event.url, issue.url)
    }

    func testMakeMapsPullRequestEventKinds() {
        let query = TestData.query()
        let pr = TestData.pr()
        let cases: [(Event, TimelineEvent.Kind)] = [
            (.ciFailed(query: query, pr: pr), .ciFailed),
            (.ciRecovered(query: query, pr: pr), .ciRecovered),
            (.reviewApproved(query: query, pr: pr), .reviewApproved),
            (.changesRequested(query: query, pr: pr), .changesRequested),
        ]

        for (source, expected) in cases {
            let event = TimelineEvent.make(from: source, at: date)
            XCTAssertEqual(event.kind, expected)
            XCTAssertEqual(event.queryID, query.id, "PR系イベントも発生元クエリに紐付ける")
            XCTAssertEqual(event.title, pr.title)
            XCTAssertEqual(event.repository, pr.repository)
            XCTAssertEqual(event.number, pr.number)
            XCTAssertEqual(event.url, pr.url)
        }
    }

    func testMakeFromNewCommentRecordsCommentSnapshot() {
        let query = TestData.query(name: "自分のPR")
        let pr = TestData.pr(id: "PR_9", title: "T", repository: "o/r", number: 9)
        let comment = TestData.latestComment(id: "C1", author: "alice", excerpt: "nice")

        let event = TimelineEvent.make(
            from: .newComment(query: query, item: .pullRequest(pr), comment: comment), at: date
        )

        XCTAssertEqual(event.kind, .newComment)
        XCTAssertEqual(event.queryID, query.id)
        XCTAssertEqual(event.title, "T")
        XCTAssertEqual(event.repository, "o/r")
        XCTAssertEqual(event.number, 9)
        XCTAssertEqual(event.url, comment.url, "開き先はコメント位置")
        XCTAssertEqual(event.commentAuthor, "alice")
        XCTAssertEqual(event.commentExcerpt, "nice")
    }

    func testMakeFromNewCommentFallsBackToItemURLWhenCommentHasNone() {
        let issue = TestData.issue(id: "I_1")
        let comment = LatestComment(
            id: "C2", author: "bob", excerpt: "hi", url: nil, isMine: false,
            createdAt: Date(timeIntervalSince1970: 1_700_000_100)
        )

        let event = TimelineEvent.make(
            from: .newComment(query: TestData.query(), item: .issue(issue), comment: comment),
            at: date
        )

        XCTAssertEqual(event.url, issue.url)
    }

    func testLegacyNotificationRowsStillDecode() throws {
        // 通知系統(2026-07廃止)が記録した行。kindを消すと配列全体のデコードが失敗して
        // 履歴が丸ごと消えるため、デコード互換だけは維持する(行自体はloadが破棄する)
        let legacy = """
        [{"id":"22222222-2222-2222-2222-222222222222","occurredAt":700000000,\
        "kind":"notification","title":"You were mentioned","repository":"o/r",\
        "url":"https://github.com/o/r/pull/1","reason":"mention",\
        "commentAuthor":"octocat","commentExcerpt":"LGTM"}]
        """

        let events = try JSONDecoder().decode([TimelineEvent].self, from: Data(legacy.utf8))

        XCTAssertEqual(events.first?.kind, .notification)
        XCTAssertEqual(events.first?.reason, "mention")
    }

    func testLegacyRowsWithoutQueryBindingStillDecode() throws {
        // クエリ紐付け導入(2026-07)前の行。queryIDが無くてもデコード自体は成功する
        // (channelID等の廃止済みキーは無視され、行はloadが破棄する)
        let legacy = """
        [{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000000,\
        "kind":"newMatch","sectionName":"旧クエリ","channelID":"CCCCCCCC-0000-4000-8000-000000000001",\
        "channelName":"旧チャンネル","title":"t","repository":"o/r","number":1,\
        "url":"https://github.com/o/r/pull/1"}]
        """

        let events = try JSONDecoder().decode([TimelineEvent].self, from: Data(legacy.utf8))

        XCTAssertEqual(events.count, 1)
        XCTAssertNil(events.first?.queryID)
        XCTAssertEqual(events.first?.number, 1)
        XCTAssertFalse(events.first?.isArchived == true, "旧保存データは未読として扱う")
    }
}

@MainActor
final class TimelineStoreTests: XCTestCase {
    private var defaults: UserDefaults!

    override func setUp() {
        super.setUp()
        defaults = UserDefaults(suiteName: "TimelineStoreTests")!
        defaults.removePersistentDomain(forName: "TimelineStoreTests")
    }

    private func event(
        number: Int, at seconds: TimeInterval, query: QueryConfig = TestData.query()
    ) -> TimelineEvent {
        TimelineEvent.make(
            from: .newMatch(query: query, item: .pullRequest(TestData.pr(id: "PR_\(number)", number: number))),
            at: Date(timeIntervalSince1970: seconds)
        )
    }

    func testLoadReturnsEmptyWhenNothingSaved() {
        XCTAssertEqual(TimelineStore(defaults: defaults).load(), [])
    }

    func testLoadReturnsEmptyForCorruptedData() {
        defaults.set(Data("not json".utf8), forKey: "timeline.v1")

        XCTAssertEqual(TimelineStore(defaults: defaults).load(), [])
    }

    func testLoadDropsRowsWithoutQueryBinding() {
        // クエリ紐付け導入(2026-07)前の行はチャンネル解決ができず、どのチャンネルにも
        // 表示されないまま残り続けるため、読み込み時に破棄する
        let legacy = """
        [{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000000,\
        "kind":"newMatch","sectionName":"旧クエリ","title":"t","repository":"o/r",\
        "number":1,"url":"https://github.com/o/r/pull/1"},\
        {"id":"22222222-2222-2222-2222-222222222222","occurredAt":700000001,\
        "kind":"newMatch","queryID":"00000000-0000-0000-0000-000000000001","title":"t2",\
        "repository":"o/r","number":2,"url":"https://github.com/o/r/pull/2"}]
        """
        defaults.set(Data(legacy.utf8), forKey: "timeline.v1")

        let events = TimelineStore(defaults: defaults).load()

        XCTAssertEqual(events.map(\.number), [2], "queryIDを持つ行だけが残る")
    }

    func testLoadDropsRetiredNotificationRows() {
        // 廃止済み通知系統の残骸はどのクエリにも属さず表示だけ残り続けるため、
        // 読み込み時に破棄する(クエリ紐付け済みの行は残す)
        let legacy = """
        [{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000001,\
        "kind":"notification","title":"You were mentioned","repository":"o/r",\
        "url":"https://github.com/o/r/pull/1","reason":"mention"},\
        {"id":"22222222-2222-2222-2222-222222222222","occurredAt":700000000,\
        "kind":"newMatch","queryID":"00000000-0000-0000-0000-000000000001","title":"t",\
        "repository":"o/r","number":1,"url":"https://github.com/o/r/pull/1"}]
        """
        defaults.set(Data(legacy.utf8), forKey: "timeline.v1")

        let events = TimelineStore(defaults: defaults).load()

        XCTAssertEqual(events.map(\.kind), [.newMatch], "通知行だけが落ち、他の行は残る")
    }

    func testQueryBindingRoundTripsThroughPersistence() {
        let store = TimelineStore(defaults: defaults)
        let query = TestData.query()

        _ = store.append([event(number: 1, at: 100, query: query)])
        let loaded = TimelineStore(defaults: defaults).load()

        XCTAssertEqual(loaded.first?.queryID, query.id)
    }

    func testAppendPrependsAndPersistsAcrossInstances() {
        let store = TimelineStore(defaults: defaults)
        let first = store.append([event(number: 1, at: 100)])
        let second = store.append([event(number: 2, at: 200), event(number: 3, at: 300)])

        XCTAssertEqual(first.map(\.number), [1])
        XCTAssertEqual(second.map(\.number), [2, 3, 1], "新しいtickのイベントが先頭に来る")
        XCTAssertEqual(TimelineStore(defaults: defaults).load().map(\.number), [2, 3, 1])
    }

    func testAppendTrimsOldestBeyondMaxEvents() {
        let store = TimelineStore(defaults: defaults)
        _ = store.append((0..<TimelineStore.maxEvents).map { event(number: $0, at: TimeInterval($0)) })

        let result = store.append([event(number: 999, at: 999)])

        XCTAssertEqual(result.count, TimelineStore.maxEvents)
        XCTAssertEqual(result.first?.number, 999)
        XCTAssertEqual(result.last?.number, TimelineStore.maxEvents - 2, "末尾(最古)の1件が捨てられる")
        XCTAssertFalse(result.contains { $0.number == TimelineStore.maxEvents - 1 })
        XCTAssertEqual(TimelineStore(defaults: defaults).load().count, TimelineStore.maxEvents)
    }

    func testArchiveMarksOnlyMatchingIDsAndPersistsWithoutDeleting() {
        let store = TimelineStore(defaults: defaults)
        let events = [event(number: 3, at: 300), event(number: 2, at: 200), event(number: 1, at: 100)]
        _ = store.append(events)
        let archivedAt = Date(timeIntervalSince1970: 400)

        let result = store.archive(ids: [events[0].id, events[2].id], at: archivedAt)

        XCTAssertEqual(result.map(\.number), [3, 2, 1], "アーカイブしても履歴は削除しない")
        XCTAssertEqual(result.map(\.archivedAt), [archivedAt, nil, archivedAt])
        XCTAssertEqual(
            TimelineStore(defaults: defaults).load().map(\.archivedAt),
            [archivedAt, nil, archivedAt],
            "アーカイブ状態を起動間で保持する"
        )
    }
}

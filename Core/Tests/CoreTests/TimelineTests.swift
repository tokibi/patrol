import Foundation
import XCTest
import Core

final class TimelineEventTests: XCTestCase {
    private let date = Date(timeIntervalSince1970: 1_800_000_000)

    func testMakeFromNewMatchWithPullRequest() {
        let section = TestData.section(name: "レビュー待ち")
        let pr = TestData.pr(id: "PR_9", title: "Add feature", repository: "octocat/hello", number: 42)

        let event = TimelineEvent.make(
            from: .newMatch(section: section, item: .pullRequest(pr)), at: date, channels: []
        )

        XCTAssertEqual(event?.kind, .newMatch)
        XCTAssertEqual(event?.occurredAt, date)
        XCTAssertEqual(event?.sectionName, "レビュー待ち")
        XCTAssertEqual(event?.title, "Add feature")
        XCTAssertEqual(event?.repository, "octocat/hello")
        XCTAssertEqual(event?.number, 42)
        XCTAssertEqual(event?.url, pr.url)
    }

    func testMakeFromNewMatchWithIssue() {
        let issue = TestData.issue(id: "I_9", title: "Broken", repository: "octocat/hello", number: 7)

        let event = TimelineEvent.make(
            from: .newMatch(section: TestData.section(), item: .issue(issue)), at: date, channels: []
        )

        XCTAssertEqual(event?.kind, .newMatch)
        XCTAssertEqual(event?.title, "Broken")
        XCTAssertEqual(event?.number, 7)
        XCTAssertEqual(event?.url, issue.url)
    }

    func testMakeSnapshotsChannelIdentityAtRecordTime() {
        let channel = TestData.channel(name: "レビュー")
        let section = TestData.section(name: "レビュー待ち", channelID: channel.id)
        let pr = TestData.pr(id: "PR_9")

        let event = TimelineEvent.make(
            from: .newMatch(section: section, item: .pullRequest(pr)), at: date,
            channels: [.defaultChannel, channel]
        )

        XCTAssertEqual(event?.channelID, channel.id)
        XCTAssertEqual(event?.channelName, "レビュー", "記録時点のチャンネル名をコピーする")
    }

    func testMakeWithUnknownChannelReferenceLeavesChannelNil() {
        // 削除済みチャンネルへの参照はどのチャンネルにも帰属させない
        let section = TestData.section(channelID: UUID())

        let event = TimelineEvent.make(
            from: .ciFailed(section: section, pr: TestData.pr()), at: date,
            channels: [.defaultChannel]
        )

        XCTAssertNil(event?.channelID)
        XCTAssertNil(event?.channelName)
    }

    func testMakeMapsPullRequestEventKinds() {
        let channel = TestData.channel(name: "レビュー")
        let section = TestData.section(channelID: channel.id)
        let pr = TestData.pr()
        let cases: [(Event, TimelineEvent.Kind)] = [
            (.ciFailed(section: section, pr: pr), .ciFailed),
            (.ciRecovered(section: section, pr: pr), .ciRecovered),
            (.reviewApproved(section: section, pr: pr), .reviewApproved),
            (.changesRequested(section: section, pr: pr), .changesRequested),
        ]

        for (source, expected) in cases {
            let event = TimelineEvent.make(from: source, at: date, channels: [channel])
            XCTAssertEqual(event?.kind, expected)
            XCTAssertEqual(event?.title, pr.title)
            XCTAssertEqual(event?.repository, pr.repository)
            XCTAssertEqual(event?.number, pr.number)
            XCTAssertEqual(event?.url, pr.url)
            XCTAssertEqual(event?.channelID, channel.id, "PR系イベントは所属チャンネルをスナップショットする")
        }
    }

    func testMakeFromNewCommentSnapshotsCommentAndChannel() {
        let channel = TestData.channel(name: "レビュー")
        let section = TestData.section(name: "自分のPR", channelID: channel.id)
        let pr = TestData.pr(id: "PR_9", title: "T", repository: "o/r", number: 9)
        let comment = TestData.latestComment(id: "C1", author: "alice", excerpt: "nice")

        let event = TimelineEvent.make(
            from: .newComment(section: section, item: .pullRequest(pr), comment: comment),
            at: date, channels: [channel]
        )

        XCTAssertEqual(event?.kind, .newComment)
        XCTAssertEqual(event?.sectionName, "自分のPR")
        XCTAssertEqual(event?.channelID, channel.id)
        XCTAssertEqual(event?.channelName, "レビュー")
        XCTAssertEqual(event?.title, "T")
        XCTAssertEqual(event?.repository, "o/r")
        XCTAssertEqual(event?.number, 9)
        XCTAssertEqual(event?.url, comment.url, "開き先はコメント位置")
        XCTAssertEqual(event?.commentAuthor, "alice")
        XCTAssertEqual(event?.commentExcerpt, "nice")
    }

    func testMakeFromNewCommentFallsBackToItemURLWhenCommentHasNone() {
        let issue = TestData.issue(id: "I_1")
        let comment = LatestComment(
            id: "C2", author: "bob", excerpt: "hi", url: nil, isMine: false,
            createdAt: Date(timeIntervalSince1970: 1_700_000_100)
        )

        let event = TimelineEvent.make(
            from: .newComment(section: TestData.section(), item: .issue(issue), comment: comment),
            at: date, channels: []
        )

        XCTAssertEqual(event?.url, issue.url)
    }

    func testMakeFromNewNotification() {
        let item = TestData.notification(
            id: "N_7", title: "You were mentioned", repository: "octocat/hello", reason: "mention"
        )

        let event = TimelineEvent.make(from: .newNotification(item), at: date, channels: [.defaultChannel])

        XCTAssertEqual(event?.kind, .notification)
        XCTAssertEqual(event?.occurredAt, date)
        XCTAssertEqual(event?.reason, "mention")
        XCTAssertNil(event?.sectionName, "通知はフィルタに属さない")
        XCTAssertNil(event?.channelID, "通知はチャンネルにも属さない(ホスト単位の別系統)")
        XCTAssertNil(event?.channelName)
        XCTAssertNil(event?.number)
        XCTAssertEqual(event?.title, "You were mentioned")
        XCTAssertEqual(event?.repository, "octocat/hello")
        XCTAssertEqual(event?.url, item.webURL)
        XCTAssertNil(event?.commentAuthor)
        XCTAssertNil(event?.commentExcerpt)
    }

    func testMakeFromNewNotificationCopiesCommentDetailAndPrefersCommentURL() {
        var item = TestData.notification(reason: "review_requested")
        item.commentAuthor = "octocat"
        item.commentExcerpt = "LGTM 👍"
        item.commentWebURL = URL(string: "https://github.com/octocat/hello/pull/12#issuecomment-1")

        let event = TimelineEvent.make(from: .newNotification(item), at: date, channels: [])

        XCTAssertEqual(event?.reason, "review_requested")
        XCTAssertEqual(event?.commentAuthor, "octocat")
        XCTAssertEqual(event?.commentExcerpt, "LGTM 👍")
        XCTAssertEqual(event?.url, item.commentWebURL, "コメントアンカー付きURLを優先する")
    }

    func testMakeFromNewNotificationWithoutURLReturnsNil() {
        let item = TestData.notification(webURL: nil)

        XCTAssertNil(
            TimelineEvent.make(from: .newNotification(item), at: date, channels: []),
            "開き先URLを導出できない通知は記録しない"
        )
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

    private func event(number: Int, at seconds: TimeInterval) -> TimelineEvent {
        TimelineEvent.make(
            from: .newMatch(section: TestData.section(), item: .pullRequest(TestData.pr(id: "PR_\(number)", number: number))),
            at: Date(timeIntervalSince1970: seconds),
            channels: []
        )!
    }

    func testLoadReturnsEmptyWhenNothingSaved() {
        XCTAssertEqual(TimelineStore(defaults: defaults).load(), [])
    }

    func testLoadReturnsEmptyForCorruptedData() {
        defaults.set(Data("not json".utf8), forKey: "timeline.v1")

        XCTAssertEqual(TimelineStore(defaults: defaults).load(), [])
    }

    func testLoadDecodesLegacyFormatWithoutNotificationFields() {
        // 通知統合(reason等の追加・sectionName等のオプショナル化)前に保存された形式
        let legacy = """
        [{"id":"11111111-1111-1111-1111-111111111111","occurredAt":700000000,\
        "kind":"newMatch","sectionName":"旧フィルタ","sectionSymbolName":"tray.full",\
        "title":"t","repository":"o/r","number":1,"url":"https://github.com/o/r/pull/1"}]
        """
        defaults.set(Data(legacy.utf8), forKey: "timeline.v1")

        let events = TimelineStore(defaults: defaults).load()

        XCTAssertEqual(events.count, 1)
        XCTAssertEqual(events.first?.sectionName, "旧フィルタ")
        XCTAssertEqual(events.first?.number, 1)
        XCTAssertNil(events.first?.reason)
        XCTAssertNil(events.first?.commentExcerpt)
        XCTAssertNil(events.first?.channelID, "チャンネルスナップショット導入前のデータはnil帰属")
        XCTAssertNil(events.first?.channelName)
    }

    func testChannelSnapshotRoundTripsThroughPersistence() {
        let store = TimelineStore(defaults: defaults)
        let channel = TestData.channel(name: "レビュー")
        let recorded = TimelineEvent.make(
            from: .newMatch(section: TestData.section(channelID: channel.id), item: .pullRequest(TestData.pr())),
            at: Date(timeIntervalSince1970: 100),
            channels: [channel]
        )!

        _ = store.append([recorded])
        let loaded = TimelineStore(defaults: defaults).load()

        XCTAssertEqual(loaded.first?.channelID, channel.id)
        XCTAssertEqual(loaded.first?.channelName, "レビュー")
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

    func testClearRemovesEverything() {
        let store = TimelineStore(defaults: defaults)
        _ = store.append([event(number: 1, at: 100)])

        store.clear()

        XCTAssertEqual(store.load(), [])
        XCTAssertEqual(TimelineStore(defaults: defaults).load(), [])
    }
}

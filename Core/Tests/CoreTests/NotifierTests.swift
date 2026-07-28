import Foundation
import XCTest
import Core

final class NotifierTests: XCTestCase {
    private let channel = TestData.channel(name: "レビュー")
    private var sec: SectionConfig {
        TestData.section(name: "レビュー待ち", channelID: channel.id)
    }

    func testMapsEventsToNotificationContents() {
        let pr = TestData.pr(id: "A", title: "Fix bug", repository: "o/r", number: 12)
        let issue = TestData.issue(id: "B", title: "Broken", repository: "o/r", number: 34)
        let notif = TestData.notification(id: "X", title: "You were mentioned", repository: "o/r")
        let events: [Event] = [
            .newMatch(section: sec, item: .pullRequest(pr)),
            .newMatch(section: sec, item: .issue(issue)),
            .ciFailed(section: sec, pr: pr),
            .newNotification(notif),
        ]

        let contents = Notifier.contents(
            for: events, channels: [channel],
            newNotificationEnabledHostIDs: [GitHubHost.dotCom.id]
        )

        XCTAssertEqual(contents.count, 4)
        XCTAssertEqual(contents[0].title, "レビューに追加", "newMatchのタイトルはチャンネル名")
        XCTAssertEqual(contents[0].body, "o/r#12 Fix bug")
        XCTAssertEqual(contents[0].url, pr.url)
        XCTAssertEqual(contents[1].body, "o/r#34 Broken")
        XCTAssertEqual(contents[1].url, issue.url)
        XCTAssertEqual(contents[2].title, "CI失敗")
        XCTAssertEqual(contents[3].title, "新着通知")
        XCTAssertEqual(contents[3].body, "o/r You were mentioned")
        XCTAssertEqual(contents[3].url, notif.webURL)
    }

    func testNewCommentRoutedByChannelToggle() {
        let commentChannel = TestData.channel(
            id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000003")!,
            name: "コメント", notifyComment: true
        )
        let commentSec = TestData.section(id: UUID(), name: "自分のPR", channelID: commentChannel.id)
        let pr = TestData.pr(id: "A", repository: "o/r", number: 12)
        let comment = TestData.latestComment(id: "C1", author: "alice", excerpt: "nice work")
        let events: [Event] = [
            // トグルOFFのチャンネル(既定値)は落ちる
            .newComment(section: sec, item: .pullRequest(pr), comment: comment),
            // トグルONのチャンネルは通知になる
            .newComment(section: commentSec, item: .pullRequest(pr), comment: comment),
            // 同一チャンネル×同一アイテムの2件目は間引かれる
            .newComment(section: commentSec, item: .pullRequest(pr), comment: comment),
        ]

        let contents = Notifier.contents(for: events, channels: [channel, commentChannel], newNotificationEnabledHostIDs: [])

        XCTAssertEqual(contents.count, 1)
        XCTAssertEqual(contents[0].title, "新しいコメント")
        XCTAssertEqual(contents[0].body, "o/r#12 alice: nice work")
        XCTAssertEqual(contents[0].url, comment.url, "開き先はコメント位置")
    }

    func testMapsRemainingEventKinds() {
        let pr = TestData.pr(id: "A")
        let events: [Event] = [
            .ciRecovered(section: sec, pr: pr),
            .reviewApproved(section: sec, pr: pr),
            .changesRequested(section: sec, pr: pr),
        ]

        let contents = Notifier.contents(for: events, channels: [channel], newNotificationEnabledHostIDs: [])

        XCTAssertEqual(contents.map(\.title), ["CI回復", "承認されました", "修正リクエスト"])
    }

    func testChannelTogglesFilterEachEventKind() {
        let pr = TestData.pr(id: "A")
        let mutedChannel = TestData.channel(
            id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000002")!,
            name: "ミュート", notifyNew: false, notifyCI: false, notifyReview: false
        )
        let mutedSec = TestData.section(channelID: mutedChannel.id)
        let events: [Event] = [
            .newMatch(section: mutedSec, item: .pullRequest(pr)),
            .ciFailed(section: mutedSec, pr: pr),
            .ciRecovered(section: mutedSec, pr: pr),
            .reviewApproved(section: mutedSec, pr: pr),
            .changesRequested(section: mutedSec, pr: pr),
            .newMatch(section: sec, item: .pullRequest(pr)),
        ]

        let contents = Notifier.contents(
            for: events, channels: [channel, mutedChannel],
            newNotificationEnabledHostIDs: []
        )

        XCTAssertEqual(contents.map(\.title), ["レビューに追加"],
                       "全トグルOFFのチャンネルのイベントは全て落ちる")
    }

    func testUnknownChannelEventsAreDropped() {
        let pr = TestData.pr(id: "A")
        let dangling = TestData.section(name: "宙ぶらりん", channelID: UUID())
        let events: [Event] = [
            .newMatch(section: dangling, item: .pullRequest(pr)),
            .ciFailed(section: dangling, pr: pr),
        ]

        let contents = Notifier.contents(for: events, channels: [channel], newNotificationEnabledHostIDs: [])

        XCTAssertTrue(contents.isEmpty, "チャンネル一覧に無いID(削除済み参照)のイベントは通知しない")
    }

    func testDedupesSameItemSameKindWithinChannel() {
        let pr = TestData.pr(id: "A")
        let secA = TestData.section(id: UUID(), name: "レビュー依頼", channelID: channel.id)
        let secB = TestData.section(id: UUID(), name: "メンション", channelID: channel.id)
        let events: [Event] = [
            .newMatch(section: secA, item: .pullRequest(pr)),
            .newMatch(section: secB, item: .pullRequest(pr)),
        ]

        let contents = Notifier.contents(for: events, channels: [channel], newNotificationEnabledHostIDs: [])

        XCTAssertEqual(contents.count, 1, "同一チャンネル内の同一アイテム同種イベントは1件にまとめる")
    }

    func testDoesNotDedupeAcrossChannelsOrKinds() {
        let pr = TestData.pr(id: "A")
        let other = TestData.channel(
            id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000003")!, name: "別枠"
        )
        let secB = TestData.section(id: UUID(), name: "メンション", channelID: other.id)
        let events: [Event] = [
            .newMatch(section: sec, item: .pullRequest(pr)),
            .newMatch(section: secB, item: .pullRequest(pr)),
            .ciFailed(section: sec, pr: pr),
        ]

        let contents = Notifier.contents(
            for: events, channels: [channel, other],
            newNotificationEnabledHostIDs: []
        )

        XCTAssertEqual(contents.map(\.title), ["レビューに追加", "別枠に追加", "CI失敗"],
                       "チャンネルやイベント種別が違えば間引かない")
    }

    func testNewNotificationIsFilteredPerHost() {
        let ghesID = UUID()
        let events: [Event] = [
            .newNotification(TestData.notification(id: "C1", title: "dotCom side")),
            .newNotification(TestData.notification(id: "G1", hostID: ghesID, title: "GHES side")),
        ]

        let contents = Notifier.contents(for: events, channels: [], newNotificationEnabledHostIDs: [ghesID])

        XCTAssertEqual(contents.map(\.body), ["octocat/hello GHES side"],
                       "通知ONのホストの新着だけがmacOS通知になる")
    }

    func testNewNotificationCanBeDisabledForAllHosts() {
        let contents = Notifier.contents(
            for: [.newNotification(TestData.notification())],
            channels: [],
            newNotificationEnabledHostIDs: []
        )

        XCTAssertTrue(contents.isEmpty)
    }
}

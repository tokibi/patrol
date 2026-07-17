import Foundation
import XCTest
import Core

final class NotifierTests: XCTestCase {
    private let sec = TestData.section(name: "レビュー待ち")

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

        let contents = Notifier.contents(for: events, newNotificationEnabledHostIDs: [GitHubHost.dotCom.id])

        XCTAssertEqual(contents.count, 4)
        XCTAssertEqual(contents[0].title, "レビュー待ちに追加")
        XCTAssertEqual(contents[0].body, "o/r#12 Fix bug")
        XCTAssertEqual(contents[0].url, pr.url)
        XCTAssertEqual(contents[1].body, "o/r#34 Broken")
        XCTAssertEqual(contents[1].url, issue.url)
        XCTAssertEqual(contents[2].title, "CI失敗")
        XCTAssertEqual(contents[3].title, "新着通知")
        XCTAssertEqual(contents[3].body, "o/r You were mentioned")
        XCTAssertEqual(contents[3].url, notif.webURL)
    }

    func testMapsRemainingEventKinds() {
        let pr = TestData.pr(id: "A")
        let events: [Event] = [
            .ciRecovered(section: sec, pr: pr),
            .reviewApproved(section: sec, pr: pr),
            .changesRequested(section: sec, pr: pr),
        ]

        let contents = Notifier.contents(for: events, newNotificationEnabledHostIDs: [])

        XCTAssertEqual(contents.map(\.title), ["CI回復", "承認されました", "修正リクエスト"])
    }

    func testSectionTogglesFilterEachEventKind() {
        let pr = TestData.pr(id: "A")
        let muted = TestData.section(notifyNew: false, notifyCI: false, notifyReview: false)
        let events: [Event] = [
            .newMatch(section: muted, item: .pullRequest(pr)),
            .ciFailed(section: muted, pr: pr),
            .ciRecovered(section: muted, pr: pr),
            .reviewApproved(section: muted, pr: pr),
            .changesRequested(section: muted, pr: pr),
            .newMatch(section: sec, item: .pullRequest(pr)),
        ]

        let contents = Notifier.contents(for: events, newNotificationEnabledHostIDs: [])

        XCTAssertEqual(contents.map(\.title), ["レビュー待ちに追加"],
                       "OFFのセクションのイベントは全て落ちる")
    }

    func testNewNotificationIsFilteredPerHost() {
        let ghesID = UUID()
        let events: [Event] = [
            .newNotification(TestData.notification(id: "C1", title: "dotCom side")),
            .newNotification(TestData.notification(id: "G1", hostID: ghesID, title: "GHES side")),
        ]

        let contents = Notifier.contents(for: events, newNotificationEnabledHostIDs: [ghesID])

        XCTAssertEqual(contents.map(\.body), ["octocat/hello GHES side"],
                       "通知ONのホストの新着だけがmacOS通知になる")
    }

    func testNewNotificationCanBeDisabledForAllHosts() {
        let contents = Notifier.contents(
            for: [.newNotification(TestData.notification())],
            newNotificationEnabledHostIDs: []
        )

        XCTAssertTrue(contents.isEmpty)
    }
}

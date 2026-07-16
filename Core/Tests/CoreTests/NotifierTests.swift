import Foundation
import XCTest
import Core

final class NotifierTests: XCTestCase {
    func testMapsEventsToNotificationContents() {
        let pr = TestData.pr(id: "A", title: "Fix bug", repository: "o/r", number: 12)
        let notif = TestData.notification(id: "X", title: "You were mentioned", repository: "o/r")
        let events: [Event] = [
            .newReviewRequest(pr),
            .ciFailed(pr),
            .newNotification(notif),
        ]

        let contents = Notifier.contents(for: events, prefs: NotificationPrefs())

        XCTAssertEqual(contents.count, 3)
        XCTAssertEqual(contents[0].title, "レビュー依頼")
        XCTAssertEqual(contents[0].body, "o/r#12 Fix bug")
        XCTAssertEqual(contents[0].url, pr.url)
        XCTAssertEqual(contents[1].title, "CI失敗")
        XCTAssertEqual(contents[1].body, "o/r#12 Fix bug")
        XCTAssertEqual(contents[2].title, "新着通知")
        XCTAssertEqual(contents[2].body, "o/r You were mentioned")
        XCTAssertEqual(contents[2].url, notif.webURL)
    }

    func testMapsRemainingEventKinds() {
        let pr = TestData.pr(id: "A", title: "Fix bug", repository: "o/r", number: 12)
        let events: [Event] = [
            .ciRecovered(pr),
            .reviewApproved(pr),
            .changesRequested(pr),
        ]

        let contents = Notifier.contents(for: events, prefs: NotificationPrefs())

        XCTAssertEqual(contents.map(\.title), ["CI回復", "承認されました", "修正リクエスト"])
    }

    func testPrefsFilterOutDisabledEventKinds() {
        let pr = TestData.pr(id: "A")
        let events: [Event] = [
            .newReviewRequest(pr),
            .ciFailed(pr),
            .ciRecovered(pr),
            .reviewApproved(pr),
            .changesRequested(pr),
        ]
        var prefs = NotificationPrefs()
        prefs.ciFailure = false
        prefs.reviewDecision = false

        let contents = Notifier.contents(for: events, prefs: prefs)

        XCTAssertEqual(contents.map(\.title), ["レビュー依頼"],
                       "ciFailureはciFailed/ciRecoveredを、reviewDecisionはapproved/changesRequestedを両方制御する")
    }

    func testNewNotificationCanBeDisabled() {
        var prefs = NotificationPrefs()
        prefs.newNotification = false

        let contents = Notifier.contents(
            for: [.newNotification(TestData.notification())],
            prefs: prefs
        )

        XCTAssertTrue(contents.isEmpty)
    }
}

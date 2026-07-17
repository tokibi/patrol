import Foundation
import XCTest
import Core

@MainActor
final class AppStateTests: XCTestCase {
    private let badged = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000A")!,
        name: "バッジ対象", notifyCI: true, badge: true
    )
    private let unbadged = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000B")!,
        name: "バッジ対象外", notifyCI: false, badge: false
    )

    func testInitialStateIsSettingUpWithZeroCounts() {
        let state = AppState()

        XCTAssertEqual(state.status, .settingUp)
        XCTAssertNil(state.snapshot)
        XCTAssertEqual(state.badgeSegments, [])
        XCTAssertEqual(state.unreadNotificationCount, 0)
        XCTAssertFalse(state.hasCIFailure)
    }

    func testBadgeSegmentsListBadgedSectionsInConfigOrder() {
        let state = AppState()
        var eye = badged
        eye.symbolName = "eye"
        state.configs = [eye, unbadged]
        state.snapshot = TestData.snapshot(
            sections: [
                TestData.sectionSnapshot(id: eye.id, items: [
                    .pullRequest(TestData.pr(id: "A")),
                    .issue(TestData.issue(id: "B")),
                ]),
                TestData.sectionSnapshot(id: unbadged.id, items: [
                    .pullRequest(TestData.pr(id: "C")),
                ]),
            ],
            notifications: [TestData.notification(id: "N")]
        )

        XCTAssertEqual(
            state.badgeSegments,
            [AppState.BadgeSegment(symbolName: "eye", count: 2)],
            "includeInBadgeのセクションだけがそれぞれの件数で並ぶ"
        )
        XCTAssertEqual(state.unreadNotificationCount, 1)
    }

    func testMenuBarNotificationCountSumsOnlyIncludedHosts() {
        let state = AppState()
        var ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com")
        ghes.includeInBadge = false
        state.hosts = [.dotCom, ghes]
        state.snapshot = TestData.snapshot(notifications: [
            TestData.notification(id: "C1"),
            TestData.notification(id: "C2"),
            TestData.notification(id: "G1", hostID: ghes.id),
            TestData.notification(id: "X1", hostID: UUID()),
        ])

        XCTAssertEqual(state.menuBarNotificationCount, 2,
                       "含めるがONのホストの通知だけを数える(一覧にないホストの通知も数えない)")
        XCTAssertEqual(state.unreadNotificationCount, 4, "レール用の未読数は全件のまま")
    }

    func testMenuBarNotificationCountIsNilWhenNoHostIsIncluded() {
        let state = AppState()
        var dotCom = GitHubHost.dotCom
        dotCom.includeInBadge = false
        state.hosts = [dotCom]
        state.snapshot = TestData.snapshot(notifications: [TestData.notification(id: "C1")])

        XCTAssertNil(state.menuBarNotificationCount, "全ホストOFFはベルごと非表示(nil)")
    }

    func testMenuBarNotificationCountIsZeroWhenIncludedHostHasNoUnread() {
        let state = AppState()
        state.hosts = [.dotCom]
        state.snapshot = TestData.snapshot()

        XCTAssertEqual(state.menuBarNotificationCount, 0, "ONのホストがあれば0件でもベルは出す")
    }

    func testHasCIFailureLooksOnlyAtCINotifyingSections() {
        let state = AppState()
        state.configs = [badged, unbadged]

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: unbadged.id, items: [.pullRequest(TestData.pr(id: "C", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "CI通知OFFのセクションの失敗は警告しない")

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: badged.id, items: [.pullRequest(TestData.pr(id: "A", ci: .failure))]),
        ])
        XCTAssertTrue(state.hasCIFailure)
    }
}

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
        XCTAssertEqual(state.badgeCount, 0)
        XCTAssertEqual(state.unreadNotificationCount, 0)
        XCTAssertFalse(state.hasCIFailure)
    }

    func testBadgeCountSumsOnlyBadgedSections() {
        let state = AppState()
        state.configs = [badged, unbadged]
        state.snapshot = TestData.snapshot(
            sections: [
                TestData.sectionSnapshot(id: badged.id, items: [
                    .pullRequest(TestData.pr(id: "A")),
                    .issue(TestData.issue(id: "B")),
                ]),
                TestData.sectionSnapshot(id: unbadged.id, items: [
                    .pullRequest(TestData.pr(id: "C")),
                ]),
            ],
            notifications: [TestData.notification(id: "N")]
        )

        XCTAssertEqual(state.badgeCount, 2, "includeInBadgeのセクションだけ合算")
        XCTAssertEqual(state.unreadNotificationCount, 1)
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

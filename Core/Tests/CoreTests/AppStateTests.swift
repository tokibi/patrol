import Foundation
import XCTest
import Core

@MainActor
final class AppStateTests: XCTestCase {
    func testInitialStateIsSettingUpWithNoBadge() {
        let state = AppState()

        XCTAssertEqual(state.status, .settingUp)
        XCTAssertNil(state.snapshot)
        XCTAssertNil(state.lastUpdated)
        XCTAssertEqual(state.badgeCount, 0)
        XCTAssertFalse(state.hasCIFailure)
    }

    func testBadgeCountAndCIFailureDeriveFromSnapshot() {
        let state = AppState()

        state.snapshot = TestData.snapshot(
            reviewRequested: [TestData.pr(id: "R1"), TestData.pr(id: "R2")],
            myPRs: [TestData.pr(id: "M", ci: .failure)],
            notifications: [TestData.notification(id: "N1")]
        )

        XCTAssertEqual(state.badgeCount, 3, "レビュー依頼2 + 未読通知1")
        XCTAssertTrue(state.hasCIFailure)
    }

    func testNoCIFailureWhenMyPRsAreHealthy() {
        let state = AppState()

        state.snapshot = TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)])

        XCTAssertEqual(state.badgeCount, 0, "自分のPRとissueはバッジに数えない")
        XCTAssertFalse(state.hasCIFailure)
    }
}

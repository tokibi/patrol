import Foundation
import XCTest
import Core

@MainActor
final class AppStateTests: XCTestCase {
    func testInitialStateIsSettingUpWithZeroCounts() {
        let state = AppState()

        XCTAssertEqual(state.status, .settingUp)
        XCTAssertNil(state.snapshot)
        XCTAssertNil(state.lastUpdated)
        XCTAssertEqual(state.reviewRequestedCount, 0)
        XCTAssertEqual(state.unreadNotificationCount, 0)
        XCTAssertFalse(state.hasCIFailure)
    }

    func testPerSectionCountsAndCIFailureDeriveFromSnapshot() {
        let state = AppState()

        state.snapshot = TestData.snapshot(
            reviewRequested: [TestData.pr(id: "R1"), TestData.pr(id: "R2")],
            myPRs: [TestData.pr(id: "M", ci: .failure)],
            notifications: [TestData.notification(id: "N1")]
        )

        XCTAssertEqual(state.reviewRequestedCount, 2)
        XCTAssertEqual(state.unreadNotificationCount, 1)
        XCTAssertTrue(state.hasCIFailure)
    }

    func testNoCIFailureWhenMyPRsAreHealthy() {
        let state = AppState()

        state.snapshot = TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)])

        XCTAssertEqual(state.reviewRequestedCount, 0, "自分のPRとissueは件数に数えない")
        XCTAssertEqual(state.unreadNotificationCount, 0)
        XCTAssertFalse(state.hasCIFailure)
    }
}

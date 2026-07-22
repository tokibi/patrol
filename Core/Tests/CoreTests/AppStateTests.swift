import Foundation
import XCTest
import Core

@MainActor
final class AppStateTests: XCTestCase {
    private let visible = TestData.channel(
        id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000A")!,
        name: "レビュー", symbolName: "eye", showsInMenuBar: true, notifyCI: true
    )
    private let hidden = TestData.channel(
        id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000B")!,
        name: "通知のみ", showsInMenuBar: false, notifyCI: false
    )
    private let secA = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000A")!,
        name: "レビュー依頼", channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000A")!
    )
    private let secB = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000B")!,
        name: "メンション", channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000A")!
    )
    private let secC = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000C")!,
        name: "通知のみ側", channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000B")!
    )
    private let unaffiliated = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000D")!,
        name: "未所属"
    )

    func testInitialStateIsSettingUpWithZeroCounts() {
        let state = AppState()

        XCTAssertEqual(state.status, .settingUp)
        XCTAssertNil(state.snapshot)
        XCTAssertEqual(state.badgeSegments, [])
        XCTAssertFalse(state.hasCIFailure)
    }

    func testBadgeSegmentsCountUniqueItemsAcrossChannelFilters() {
        let state = AppState()
        state.channels = [visible, hidden]
        state.configs = [secA, secB, secC, unaffiliated]
        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: secA.id, items: [
                .pullRequest(TestData.pr(id: "A")),
                .issue(TestData.issue(id: "B")),
            ]),
            TestData.sectionSnapshot(id: secB.id, items: [
                .pullRequest(TestData.pr(id: "A")),
                .pullRequest(TestData.pr(id: "C")),
            ]),
            TestData.sectionSnapshot(id: secC.id, items: [.pullRequest(TestData.pr(id: "X"))]),
            TestData.sectionSnapshot(id: unaffiliated.id, items: [.pullRequest(TestData.pr(id: "Y"))]),
        ])

        XCTAssertEqual(
            state.badgeSegments,
            [AppState.BadgeSegment(symbolName: "eye", count: 3)],
            "表示オンのチャンネルだけが並び、件数は所属フィルタ横断のユニーク数(A,B,C)"
        )
    }

    func testBadgeSegmentsShowVisibleChannelsWithZeroCount() {
        let state = AppState()
        state.channels = [visible, TestData.channel(
            id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000E")!,
            name: "空", symbolName: "tray", showsInMenuBar: true
        )]
        state.configs = [secA]
        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: secA.id, items: []),
        ])

        XCTAssertEqual(
            state.badgeSegments,
            [
                AppState.BadgeSegment(symbolName: "eye", count: 0),
                AppState.BadgeSegment(symbolName: "tray", count: 0),
            ],
            "0件・所属フィルタなしでも表示オンのチャンネルはセグメントに出る"
        )
    }

    func testHasCIFailureLooksOnlyAtCINotifyingChannels() {
        let state = AppState()
        state.channels = [visible, hidden]
        state.configs = [secA, secC, unaffiliated]

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: secC.id, items: [.pullRequest(TestData.pr(id: "C", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "CI通知OFFのチャンネルの失敗は警告しない")

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: unaffiliated.id, items: [.pullRequest(TestData.pr(id: "D", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "未所属フィルタの失敗は警告しない")

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: secA.id, items: [.pullRequest(TestData.pr(id: "A", ci: .failure))]),
        ])
        XCTAssertTrue(state.hasCIFailure, "CI通知ONのチャンネルに所属するフィルタの失敗で警告する")
    }
}

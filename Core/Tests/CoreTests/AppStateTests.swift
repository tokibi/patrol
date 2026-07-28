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
    /// 通知なしチャンネル(表示OFF・通知OFF)所属のフィルタ。旧・未所属の移行先の代表
    private let mutedSection = TestData.section(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000D")!,
        name: "アプリ内のみ", channelID: ChannelConfig.mutedChannel.id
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
        state.channels = [visible, hidden, .mutedChannel]
        state.configs = [secA, secB, secC, mutedSection]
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
            TestData.sectionSnapshot(id: mutedSection.id, items: [.pullRequest(TestData.pr(id: "Y"))]),
        ])

        XCTAssertEqual(
            state.badgeSegments,
            [AppState.BadgeSegment(symbolName: "eye", count: 3)],
            "表示オンのチャンネルだけが並び、件数は所属フィルタ横断のユニーク数(A,B,C)。通知なしチャンネルは表示OFFなので出ない"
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
        state.channels = [visible, hidden, .mutedChannel]
        state.configs = [secA, secC, mutedSection]

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: secC.id, items: [.pullRequest(TestData.pr(id: "C", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "CI通知OFFのチャンネルの失敗は警告しない")

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: mutedSection.id, items: [.pullRequest(TestData.pr(id: "D", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "通知なしチャンネル(CI通知OFF)所属フィルタの失敗は警告しない")

        state.snapshot = TestData.snapshot(sections: [
            TestData.sectionSnapshot(id: secA.id, items: [.pullRequest(TestData.pr(id: "A", ci: .failure))]),
        ])
        XCTAssertTrue(state.hasCIFailure, "CI通知ONのチャンネルに所属するフィルタの失敗で警告する")
    }
}

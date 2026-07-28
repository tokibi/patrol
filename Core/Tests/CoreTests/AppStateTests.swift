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
            [AppState.BadgeSegment(channelID: visible.id, symbolName: "eye", count: 3)],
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
                AppState.BadgeSegment(channelID: visible.id, symbolName: "eye", count: 0),
                AppState.BadgeSegment(
                    channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000E")!,
                    symbolName: "tray", count: 0
                ),
            ],
            "0件・所属フィルタなしでも表示オンのチャンネルはセグメントに出る"
        )
    }

    // MARK: - チャンネル選択とスコープ(Phase 17)

    private func makeDefaults() -> UserDefaults {
        let defaults = UserDefaults(suiteName: "AppStateSelectionTests")!
        defaults.removePersistentDomain(forName: "AppStateSelectionTests")
        return defaults
    }

    private func timelineEvent(
        id: String, kind: TimelineEvent.Kind = .newMatch, channelID: UUID? = nil, channelName: String? = nil
    ) -> TimelineEvent {
        TimelineEvent(
            id: UUID(uuidString: "EEEEEEEE-0000-4000-8000-00000000000\(id)")!,
            occurredAt: Date(timeIntervalSince1970: 1_800_000_000),
            kind: kind,
            sectionName: kind == .notification ? nil : "フィルタ",
            channelID: channelID,
            channelName: channelName,
            title: "t",
            repository: "o/r",
            number: kind == .notification ? nil : 1,
            url: URL(string: "https://github.com/o/r/pull/1")!
        )
    }

    func testSetSelectedChannelPersistsAndRestoresAcrossInstances() {
        let defaults = makeDefaults()
        let state = AppState(defaults: defaults)
        state.channels = [visible, .defaultChannel]

        state.setSelectedChannel(visible.id)

        XCTAssertEqual(state.selectedChannelID, visible.id)
        XCTAssertEqual(AppState(defaults: defaults).selectedChannelID, visible.id, "選択は起動間で保持される")
    }

    func testSetSelectedChannelFallsBackToDefaultForUnknownOrNilID() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, .defaultChannel]

        state.setSelectedChannel(UUID())
        XCTAssertEqual(state.selectedChannelID, ChannelConfig.defaultChannel.id, "存在しないIDはdefaultへ寄せる")

        state.setSelectedChannel(nil)
        XCTAssertEqual(state.selectedChannelID, ChannelConfig.defaultChannel.id, "nilはdefault扱い")
    }

    func testEffectiveSelectedChannelIDFallsBackWhenSelectionWasDeleted() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, .defaultChannel]
        state.setSelectedChannel(visible.id)

        state.channels = [.defaultChannel] // 選択中チャンネルが削除された

        XCTAssertEqual(state.effectiveSelectedChannelID, ChannelConfig.defaultChannel.id)
    }

    func testEffectiveSelectedChannelIDIsDefaultWhenNothingSelected() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, .defaultChannel]

        XCTAssertEqual(state.effectiveSelectedChannelID, ChannelConfig.defaultChannel.id)
    }

    func testFilterConfigsInChannelPreservesStoredOrder() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA, secC, secB] // secA/secB = visibleチャンネル、secC = hiddenチャンネル

        XCTAssertEqual(state.filterConfigs(inChannel: visible.id), [secA, secB])
        XCTAssertEqual(state.filterConfigs(inChannel: hidden.id), [secC])
        XCTAssertEqual(state.filterConfigs(inChannel: UUID()), [])
    }

    func testTimelineEventsInChannelScopesAndPassesNotificationsThrough() {
        let state = AppState(defaults: makeDefaults())
        let inA = timelineEvent(id: "1", channelID: visible.id)
        let inB = timelineEvent(id: "2", channelID: hidden.id)
        let notification = timelineEvent(id: "3", kind: .notification)
        let legacy = timelineEvent(id: "4") // 旧データ: PR/issue系でchannelID nil
        state.timelineEvents = [inA, inB, notification, legacy]

        XCTAssertEqual(
            state.timelineEvents(inChannel: visible.id), [inA, notification],
            "選択チャンネル帰属 + 通知(チャンネル横断)。旧データのnil帰属は出さない"
        )
        XCTAssertEqual(state.timelineEvents(inChannel: hidden.id), [inB, notification])
    }

    func testTimelineEventsInChannelNilFallsBackToDefaultChannel() {
        let state = AppState(defaults: makeDefaults())
        let inDefault = timelineEvent(id: "5", channelID: ChannelConfig.defaultChannel.id)
        let inA = timelineEvent(id: "6", channelID: visible.id)
        state.timelineEvents = [inDefault, inA]

        XCTAssertEqual(state.timelineEvents(inChannel: nil), [inDefault])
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

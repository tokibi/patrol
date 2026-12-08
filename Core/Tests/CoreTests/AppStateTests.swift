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
    private let secA = TestData.query(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000A")!,
        name: "レビュー依頼", channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000A")!
    )
    private let secB = TestData.query(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000B")!,
        name: "メンション", channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000A")!
    )
    private let secC = TestData.query(
        id: UUID(uuidString: "00000000-0000-0000-0000-00000000000C")!,
        name: "通知のみ側", channelID: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000B")!
    )
    /// 通知なしチャンネル(表示OFF・通知OFF)所属のクエリ。旧・未所属の移行先の代表
    private let mutedQuery = TestData.query(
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
        state.configs = [secA, secB, secC, mutedQuery]
        state.snapshot = TestData.snapshot(queries: [
            TestData.querySnapshot(id: secA.id, items: [
                .pullRequest(TestData.pr(id: "A")),
                .issue(TestData.issue(id: "B")),
            ]),
            TestData.querySnapshot(id: secB.id, items: [
                .pullRequest(TestData.pr(id: "A")),
                .pullRequest(TestData.pr(id: "C")),
            ]),
            TestData.querySnapshot(id: secC.id, items: [.pullRequest(TestData.pr(id: "X"))]),
            TestData.querySnapshot(id: mutedQuery.id, items: [.pullRequest(TestData.pr(id: "Y"))]),
        ])

        XCTAssertEqual(
            state.badgeSegments,
            [AppState.BadgeSegment(channelID: visible.id, symbolName: "eye", count: 3)],
            "表示オンのチャンネルだけが並び、件数は所属クエリ横断のユニーク数(A,B,C)。通知なしチャンネルは表示OFFなので出ない"
        )
    }

    func testBadgeSegmentsShowVisibleChannelsWithZeroCount() {
        let state = AppState()
        state.channels = [visible, TestData.channel(
            id: UUID(uuidString: "CCCCCCCC-0000-4000-8000-00000000000E")!,
            name: "空", symbolName: "tray", showsInMenuBar: true
        )]
        state.configs = [secA]
        state.snapshot = TestData.snapshot(queries: [
            TestData.querySnapshot(id: secA.id, items: []),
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
            "0件・所属クエリなしでも表示オンのチャンネルはセグメントに出る"
        )
    }

    // MARK: - チャンネル選択とスコープ(Phase 17)

    private func makeDefaults() -> UserDefaults {
        let defaults = UserDefaults(suiteName: "AppStateSelectionTests")!
        defaults.removePersistentDomain(forName: "AppStateSelectionTests")
        return defaults
    }

    private func timelineEvent(
        id: String,
        kind: TimelineEvent.Kind = .newMatch,
        queryID: UUID?,
        at seconds: TimeInterval = 1_800_000_000,
        number: Int? = 1,
        archivedAt: Date? = nil
    ) -> TimelineEvent {
        TimelineEvent(
            id: UUID(uuidString: "EEEEEEEE-0000-4000-8000-00000000000\(id)")!,
            occurredAt: Date(timeIntervalSince1970: seconds),
            kind: kind,
            queryID: queryID,
            title: "t",
            repository: "o/r",
            number: number,
            url: URL(string: "https://github.com/o/r/pull/1")!,
            archivedAt: archivedAt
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

    func testQueryCollapseStateSurvivesChannelSwitches() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, hidden]
        state.configs = [secA, secC]
        state.setSelectedChannel(visible.id)

        state.toggleQueryCollapsed(secA.id)
        state.setSelectedChannel(hidden.id)
        state.setSelectedChannel(visible.id)

        XCTAssertTrue(state.isQueryCollapsed(secA.id), "元のチャンネルへ戻ってもクエリの閉状態を保つ")
        XCTAssertFalse(state.isQueryCollapsed(secC.id), "別チャンネルのクエリには影響しない")
    }

    func testQueryCollapseStatePersistsAndRestoresAcrossInstances() {
        let defaults = makeDefaults()
        let state = AppState(defaults: defaults)

        state.toggleQueryCollapsed(secA.id)

        let restored = AppState(defaults: defaults)
        XCTAssertTrue(restored.isQueryCollapsed(secA.id), "クエリの閉状態は起動間でも保持される")

        restored.expandQuery(secA.id)
        XCTAssertFalse(AppState(defaults: defaults).isQueryCollapsed(secA.id), "開状態への変更も保存される")
    }

    func testSetSelectedChannelFallsBackToFirstForUnknownOrNilID() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, .defaultChannel]

        state.setSelectedChannel(UUID())
        XCTAssertEqual(state.selectedChannelID, visible.id, "存在しないIDは先頭チャンネルへ寄せる")

        state.setSelectedChannel(nil)
        XCTAssertEqual(state.selectedChannelID, visible.id, "nilも先頭チャンネル扱い")
    }

    func testSetSelectedChannelClearsSelectionWhenNoChannels() {
        let defaults = makeDefaults()
        let state = AppState(defaults: defaults)
        state.channels = [visible]
        state.setSelectedChannel(visible.id)

        state.channels = [] // 全チャンネルが削除された
        state.setSelectedChannel(visible.id)

        XCTAssertNil(state.selectedChannelID, "チャンネル0件では未選択に戻す")
        XCTAssertNil(AppState(defaults: defaults).selectedChannelID, "未選択も起動間で保持される")
    }

    func testEffectiveSelectedChannelIDFallsBackWhenSelectionWasDeleted() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, .defaultChannel]
        state.setSelectedChannel(visible.id)

        state.channels = [.defaultChannel] // 選択中チャンネルが削除された

        XCTAssertEqual(state.effectiveSelectedChannelID, ChannelConfig.defaultChannel.id)
    }

    func testEffectiveSelectedChannelIDIsFirstWhenNothingSelected() {
        let state = AppState(defaults: makeDefaults())
        state.channels = [visible, .defaultChannel]

        XCTAssertEqual(state.effectiveSelectedChannelID, visible.id, "未選択は先頭チャンネルに読み替える")
    }

    func testEffectiveSelectedChannelIDMatchesNoChannelWhenChannelsEmpty() {
        let state = AppState(defaults: makeDefaults())
        state.channels = []

        // 0件では番兵idが返り、どのチャンネル照合・クエリ絞り込みにも一致しない
        XCTAssertEqual(state.effectiveSelectedChannelID, ChannelConfig.defaultChannel.id)
        XCTAssertEqual(state.queryConfigs(inChannel: state.effectiveSelectedChannelID), [])
    }

    func testFilterConfigsInChannelPreservesStoredOrder() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA, secC, secB] // secA/secB = visibleチャンネル、secC = hiddenチャンネル

        XCTAssertEqual(state.queryConfigs(inChannel: visible.id), [secA, secB])
        XCTAssertEqual(state.queryConfigs(inChannel: hidden.id), [secC])
        XCTAssertEqual(state.queryConfigs(inChannel: UUID()), [])
    }

    func testTimelineEventsInChannelResolveViaCurrentQueryChannel() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA, secC]
        let inA = timelineEvent(id: "1", queryID: secA.id)
        let inB = timelineEvent(id: "2", queryID: secC.id)
        let legacy = timelineEvent(id: "4", queryID: nil) // クエリ紐付け導入前の旧データ
        state.timelineEvents = [inA, inB, legacy]

        XCTAssertEqual(
            state.timelineEvents(inChannel: visible.id), [inA],
            "クエリの現在の所属チャンネルで解決する。queryIDなしの旧データは出さない"
        )
        XCTAssertEqual(state.timelineEvents(inChannel: hidden.id), [inB])
    }

    func testTimelineEventsInChannelCanFilterUnreadAndArchived() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA, secC]
        let unread = timelineEvent(id: "1", queryID: secA.id)
        let archived = timelineEvent(
            id: "2", queryID: secA.id, archivedAt: Date(timeIntervalSince1970: 1_800_000_100)
        )
        let otherChannel = timelineEvent(id: "3", queryID: secC.id)
        state.timelineEvents = [unread, archived, otherChannel]

        XCTAssertEqual(state.timelineEvents(inChannel: visible.id, archived: false), [unread])
        XCTAssertEqual(state.timelineEvents(inChannel: visible.id, archived: true), [archived])
    }

    func testTimelineEventsFollowQueryChannelMove() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA]
        let event = timelineEvent(id: "1", queryID: secA.id)
        state.timelineEvents = [event]
        XCTAssertEqual(state.timelineEvents(inChannel: visible.id), [event])

        var moved = secA
        moved.channelID = hidden.id // クエリをチャンネル移動
        state.configs = [moved]

        XCTAssertEqual(state.timelineEvents(inChannel: visible.id), [], "移動元からは消える")
        XCTAssertEqual(state.timelineEvents(inChannel: hidden.id), [event], "過去のイベントも移動先へ付いていく")
    }

    func testTimelineEventsHiddenWhenQueryDeleted() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA]
        state.timelineEvents = [timelineEvent(id: "1", queryID: secA.id)]

        state.configs = [] // クエリ削除

        XCTAssertEqual(state.timelineEvents(inChannel: visible.id), [], "削除済みクエリのイベントは出さない")
    }

    func testTimelineEventsInChannelNilFallsBackToDefaultChannel() {
        let state = AppState(defaults: makeDefaults())
        let defaultQuery = TestData.query(
            id: UUID(uuidString: "00000000-0000-0000-0000-00000000000E")!,
            channelID: ChannelConfig.defaultChannel.id
        )
        state.configs = [defaultQuery, secA]
        let inDefault = timelineEvent(id: "5", queryID: defaultQuery.id)
        let inA = timelineEvent(id: "6", queryID: secA.id)
        state.timelineEvents = [inDefault, inA]

        XCTAssertEqual(state.timelineEvents(inChannel: nil), [inDefault])
    }

    func testTimelineEntriesCollapseSameDetectionAcrossQueries() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA, secB] // どちらもvisibleチャンネル所属
        let byA = timelineEvent(id: "1", queryID: secA.id)
        let byB = timelineEvent(id: "2", queryID: secB.id) // 同時刻・同種・同一アイテム
        state.timelineEvents = [byA, byB]

        let entries = state.timelineEntries(inChannel: visible.id)

        XCTAssertEqual(entries.count, 1, "同じ検知は1行に畳む")
        XCTAssertEqual(entries.first?.event, byA, "保存順の先頭が代表になる")
        XCTAssertEqual(
            entries.first?.queryNames, ["レビュー依頼", "メンション"],
            "拾ったクエリの現在名を併記する"
        )
    }

    func testTimelineEntriesKeepSeparateDetections() {
        let state = AppState(defaults: makeDefaults())
        state.configs = [secA, secB]
        let first = timelineEvent(id: "1", queryID: secA.id, at: 100)
        let laterSameItem = timelineEvent(id: "2", queryID: secB.id, at: 200) // 別時刻=別の出来事
        let otherItem = timelineEvent(id: "3", queryID: secB.id, at: 100, number: 9) // 同時刻でも別アイテム
        state.timelineEvents = [laterSameItem, otherItem, first]

        let entries = state.timelineEntries(inChannel: visible.id)

        XCTAssertEqual(entries.count, 3, "時刻かアイテムが違えば畳まない")
        XCTAssertEqual(entries.map(\.queryNames), [["メンション"], ["メンション"], ["レビュー依頼"]])
    }

    func testTimelineEntriesMergeDuplicateQueryNames() {
        let state = AppState(defaults: makeDefaults())
        let sameName = TestData.query(
            id: UUID(uuidString: "00000000-0000-0000-0000-00000000000F")!,
            name: secA.name, channelID: visible.id
        )
        state.configs = [secA, sameName]
        state.timelineEvents = [
            timelineEvent(id: "1", queryID: secA.id),
            timelineEvent(id: "2", queryID: sameName.id),
        ]

        let entries = state.timelineEntries(inChannel: visible.id)

        XCTAssertEqual(entries.first?.queryNames, [secA.name], "同名クエリの併記は1つにまとめる")
    }

    func testHasCIFailureLooksOnlyAtCINotifyingChannels() {
        let state = AppState()
        state.channels = [visible, hidden, .mutedChannel]
        state.configs = [secA, secC, mutedQuery]

        state.snapshot = TestData.snapshot(queries: [
            TestData.querySnapshot(id: secC.id, items: [.pullRequest(TestData.pr(id: "C", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "CI通知OFFのチャンネルの失敗は警告しない")

        state.snapshot = TestData.snapshot(queries: [
            TestData.querySnapshot(id: mutedQuery.id, items: [.pullRequest(TestData.pr(id: "D", ci: .failure))]),
        ])
        XCTAssertFalse(state.hasCIFailure, "通知なしチャンネル(CI通知OFF)所属クエリの失敗は警告しない")

        state.snapshot = TestData.snapshot(queries: [
            TestData.querySnapshot(id: secA.id, items: [.pullRequest(TestData.pr(id: "A", ci: .failure))]),
        ])
        XCTAssertTrue(state.hasCIFailure, "CI通知ONのチャンネルに所属するクエリの失敗で警告する")
    }
}

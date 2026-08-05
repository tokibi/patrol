import Foundation
import XCTest
import Core

extension TestData {
    static func channel(
        id: UUID = UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000001")!,
        name: String = "仕事",
        symbolName: String = "tray.full",
        showsInMenuBar: Bool = true,
        notifyNew: Bool = true,
        notifyCI: Bool = true,
        notifyReview: Bool = true,
        notifyComment: Bool = false
    ) -> ChannelConfig {
        ChannelConfig(
            id: id,
            name: name,
            symbolName: symbolName,
            showsInMenuBar: showsInMenuBar,
            notifyOnNewMatch: notifyNew,
            notifyOnCIChange: notifyCI,
            notifyOnReviewDecision: notifyReview,
            notifyOnNewComment: notifyComment
        )
    }
}

@MainActor
final class ChannelConfigStoreTests: XCTestCase {
    private var defaults: UserDefaults!

    override func setUp() {
        super.setUp()
        defaults = UserDefaults(suiteName: "ChannelConfigStoreTests")!
        defaults.removePersistentDomain(forName: "ChannelConfigStoreTests")
    }

    func testLoadReturnsDefaultAndMutedChannelsWhenNothingSaved() {
        let store = ChannelConfigStore(defaults: defaults)

        let channels = store.load()

        XCTAssertEqual(channels, [ChannelConfig.defaultChannel, ChannelConfig.mutedChannel])
        XCTAssertEqual(channels, store.load(), "idは呼び出しごとに変わらない")
        XCTAssertEqual(
            ChannelConfigStore(defaults: defaults).load(), channels,
            "シードは永続化され、別インスタンスのloadでも維持される"
        )
    }

    func testDefaultChannelInitialValues() {
        let channel = ChannelConfig.defaultChannel

        XCTAssertEqual(channel.name, "デフォルト")
        XCTAssertEqual(channel.symbolName, "tray.full")
        XCTAssertTrue(channel.showsInMenuBar)
        XCTAssertTrue(channel.notifyOnNewMatch)
        XCTAssertFalse(channel.notifyOnCIChange)
        XCTAssertFalse(channel.notifyOnReviewDecision)
    }

    func testMutedChannelInitialValues() {
        let channel = ChannelConfig.mutedChannel

        XCTAssertEqual(channel.name, "通知なし")
        XCTAssertEqual(channel.symbolName, "bell.slash")
        XCTAssertFalse(channel.showsInMenuBar)
        XCTAssertFalse(channel.notifyOnNewMatch)
        XCTAssertFalse(channel.notifyOnCIChange)
        XCTAssertFalse(channel.notifyOnReviewDecision)
    }

    func testLoadSeedsMutedChannelAtTailForLegacyData() {
        let store = ChannelConfigStore(defaults: defaults)
        let custom = TestData.channel()
        // Phase 17以前の保存データ: mutedChannel が存在しない
        store.save([.defaultChannel, custom])

        let loaded = store.load()

        XCTAssertEqual(loaded, [.defaultChannel, custom, .mutedChannel], "mutedChannelは末尾に補完される")
    }

    func testDeletedMutedChannelIsNotResurrected() {
        let store = ChannelConfigStore(defaults: defaults)
        let custom = TestData.channel()
        _ = store.load() // シード(フラグが立つ)

        store.save([.defaultChannel, custom]) // ユーザーがmutedChannelを削除

        XCTAssertEqual(store.load(), [.defaultChannel, custom], "削除されたmutedChannelは復活しない")
    }

    func testSaveThenLoadRoundTripsIncludingOrder() {
        let store = ChannelConfigStore(defaults: defaults)
        let channels = [TestData.channel(name: "CI監視"), ChannelConfig.mutedChannel, ChannelConfig.defaultChannel]

        store.save(channels)

        XCTAssertEqual(store.load(), channels, "並び順(=メニューバーのセグメント順)が保存される。シードは既存のmutedChannelを動かさない")
    }

    func testDeletedDefaultChannelIsNotResurrected() {
        let store = ChannelConfigStore(defaults: defaults)
        let custom = TestData.channel()

        store.save([custom]) // デフォルトチャンネルが削除済みの保存データ

        XCTAssertEqual(store.load(), [custom, .mutedChannel], "削除されたデフォルトチャンネルは復活しない")
    }

    func testLoadAllowsEmptyChannels() {
        let store = ChannelConfigStore(defaults: defaults)
        _ = store.load() // シード(フラグが立つ)

        store.save([]) // ユーザーが全チャンネルを削除

        XCTAssertEqual(store.load(), [], "チャンネル0件は許容され、規定チャンネルは復活しない")
    }

    func testLoadKeepsAllChannelsHiddenAsSaved() {
        let store = ChannelConfigStore(defaults: defaults)
        var defaultChannel = ChannelConfig.defaultChannel
        defaultChannel.showsInMenuBar = false
        let custom = TestData.channel(showsInMenuBar: false)

        store.save([defaultChannel, custom])
        let loaded = store.load()

        XCTAssertFalse(loaded[0].showsInMenuBar, "全チャンネル非表示も保存どおり(メニューバーはフォールバックアイコンが守る)")
        XCTAssertFalse(loaded[1].showsInMenuBar)
    }

    func testChannelCodableRoundTrip() throws {
        let channel = TestData.channel(showsInMenuBar: false, notifyCI: false, notifyComment: true)

        let data = try JSONEncoder().encode(channel)
        let decoded = try JSONDecoder().decode(ChannelConfig.self, from: data)

        XCTAssertEqual(decoded, channel)
    }

    func testDecodingLegacyJSONWithoutNewCommentToggle() throws {
        // Phase 18以前の保存データには notifyOnNewComment キーがない
        let legacy = #"""
        {"id": "CCCCCCCC-0000-4000-8000-000000000001", "name": "仕事",
         "symbolName": "tray.full", "showsInMenuBar": true,
         "notifyOnNewMatch": true, "notifyOnCIChange": true, "notifyOnReviewDecision": false}
        """#

        let decoded = try JSONDecoder().decode(ChannelConfig.self, from: Data(legacy.utf8))

        XCTAssertEqual(decoded.name, "仕事")
        XCTAssertFalse(decoded.notifyOnNewComment, "キーなしはOFF(既定値)で補完される")
        XCTAssertTrue(decoded.notifyOnCIChange, "既存キーは通常通り読める")
    }

    func testBuiltInChannelsDefaultNewCommentOff() {
        XCTAssertFalse(ChannelConfig.defaultChannel.notifyOnNewComment)
        XCTAssertFalse(ChannelConfig.mutedChannel.notifyOnNewComment)
    }
}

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
        notifyReview: Bool = true
    ) -> ChannelConfig {
        ChannelConfig(
            id: id,
            name: name,
            symbolName: symbolName,
            showsInMenuBar: showsInMenuBar,
            notifyOnNewMatch: notifyNew,
            notifyOnCIChange: notifyCI,
            notifyOnReviewDecision: notifyReview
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

    func testLoadReturnsDefaultChannelWhenNothingSaved() {
        let store = ChannelConfigStore(defaults: defaults)

        let channels = store.load()

        XCTAssertEqual(channels, [ChannelConfig.defaultChannel])
        XCTAssertEqual(channels, store.load(), "デフォルトチャンネルのidは呼び出しごとに変わらない")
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

    func testSaveThenLoadRoundTripsIncludingOrder() {
        let store = ChannelConfigStore(defaults: defaults)
        let channels = [TestData.channel(name: "CI監視"), ChannelConfig.defaultChannel]

        store.save(channels)

        XCTAssertEqual(store.load(), channels, "並び順(=メニューバーのセグメント順)が保存される")
    }

    func testLoadInsertsMissingDefaultChannelAtHead() {
        let store = ChannelConfigStore(defaults: defaults)
        let custom = TestData.channel()

        store.save([custom])

        XCTAssertEqual(store.load(), [.defaultChannel, custom])
    }

    func testLoadForcesDefaultChannelVisibleWhenAllHidden() {
        let store = ChannelConfigStore(defaults: defaults)
        var defaultChannel = ChannelConfig.defaultChannel
        defaultChannel.showsInMenuBar = false
        let custom = TestData.channel(showsInMenuBar: false)

        store.save([defaultChannel, custom])
        let loaded = store.load()

        XCTAssertTrue(loaded[0].showsInMenuBar, "表示オンが1つも無ければデフォルトチャンネルをオンに直す")
        XCTAssertFalse(loaded[1].showsInMenuBar, "他のチャンネルの設定は変えない")
    }

    func testChannelCodableRoundTrip() throws {
        let channel = TestData.channel(showsInMenuBar: false, notifyCI: false)

        let data = try JSONEncoder().encode(channel)
        let decoded = try JSONDecoder().decode(ChannelConfig.self, from: data)

        XCTAssertEqual(decoded, channel)
    }
}

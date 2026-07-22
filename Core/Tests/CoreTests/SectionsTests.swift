import Foundation
import XCTest
import Core

final class WorkItemTests: XCTestCase {
    func testIdAndPullRequestAccessor() {
        let pr = TestData.pr(id: "PR_1")
        let issue = TestData.issue(id: "I_1")

        XCTAssertEqual(WorkItem.pullRequest(pr).id, "PR_1")
        XCTAssertEqual(WorkItem.issue(issue).id, "I_1")
        XCTAssertEqual(WorkItem.pullRequest(pr).pullRequest, pr)
        XCTAssertNil(WorkItem.issue(issue).pullRequest)
    }
}

@MainActor
final class SectionConfigStoreTests: XCTestCase {
    private var defaults: UserDefaults!

    override func setUp() {
        super.setUp()
        defaults = UserDefaults(suiteName: "SectionConfigStoreTests")!
        defaults.removePersistentDomain(forName: "SectionConfigStoreTests")
    }

    func testLoadReturnsPresetsWhenNothingSaved() {
        let store = SectionConfigStore(defaults: defaults)

        let sections = store.load()

        XCTAssertEqual(sections.map(\.name), ["レビュー依頼", "自分のPR", "アサインissue"])
        XCTAssertEqual(sections[0].query, "is:open is:pr review-requested:@me")
        XCTAssertEqual(sections[1].query, "is:open is:pr author:@me")
        XCTAssertEqual(sections[2].query, "is:open is:issue assignee:@me")
        XCTAssertEqual(sections, store.load(), "プリセットのidは呼び出しごとに変わらない(差分検出が壊れるため)")
    }

    func testSaveThenLoadRoundTrips() {
        let store = SectionConfigStore(defaults: defaults)
        let custom = [TestData.section(name: "レビュー待ち", query: "is:open is:pr review-requested:@me label:need_review")]

        store.save(custom)

        XCTAssertEqual(store.load(), custom)
    }

    func testConfigCodableRoundTrip() throws {
        var section = TestData.section()
        section.symbolName = "flag"
        section.isVisible = false
        section.hostID = UUID(uuidString: "AAAAAAAA-0000-4000-8000-000000000001")!
        section.channelID = UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000001")!

        let data = try JSONEncoder().encode(section)
        let decoded = try JSONDecoder().decode(SectionConfig.self, from: data)

        XCTAssertEqual(decoded, section)
    }

    func testDecodingLegacyJSONFillsDefaults() throws {
        // Phase 5時点の保存データにはsymbolName/isVisible/hostIDがない
        let legacy = #"""
        {"id": "00000000-0000-0000-0000-000000000001", "name": "旧セクション",
         "query": "is:open is:pr author:@me",
         "notifyOnNewMatch": true, "notifyOnCIChange": false,
         "notifyOnReviewDecision": false, "includeInBadge": true}
        """#

        let decoded = try JSONDecoder().decode(SectionConfig.self, from: Data(legacy.utf8))

        XCTAssertEqual(decoded.symbolName, "tray.full")
        XCTAssertTrue(decoded.isVisible)
        XCTAssertEqual(decoded.name, "旧セクション")
        XCTAssertNil(decoded.hostID, "hostIDなしの旧データはgithub.com(nil)扱い")
        XCTAssertNil(decoded.channelID, "channelIDなしの旧データは未所属扱い")
    }

    func testDecodingJSONWithoutRetiredToggleKeys() throws {
        // Phase 16以降の保存データには通知3トグル・バッジトグルのキーがない
        let json = #"""
        {"id": "00000000-0000-0000-0000-000000000001", "name": "新形式",
         "query": "is:open is:pr author:@me"}
        """#

        let decoded = try JSONDecoder().decode(SectionConfig.self, from: Data(json.utf8))

        XCTAssertEqual(decoded.name, "新形式")
        XCTAssertNil(decoded.channelID)
    }

    func testPresetsChannelAffiliation() {
        let presets = SectionConfigStore.presets

        XCTAssertEqual(presets[0].channelID, ChannelConfig.defaultChannel.id, "レビュー依頼はデフォルトチャンネル所属")
        XCTAssertNil(presets[1].channelID, "自分のPRは未所属")
        XCTAssertNil(presets[2].channelID, "アサインissueは未所属")
    }

    func testPresetsHaveDistinctSymbols() {
        let symbols = SectionConfigStore.presets.map(\.symbolName)
        XCTAssertEqual(symbols.count, Set(symbols).count, "プリセットのアイコンは重複しない")
    }
}

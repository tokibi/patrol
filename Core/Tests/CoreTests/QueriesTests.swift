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
final class QueryConfigStoreTests: XCTestCase {
    private var defaults: UserDefaults!

    override func setUp() {
        super.setUp()
        defaults = UserDefaults(suiteName: "QueryConfigStoreTests")!
        defaults.removePersistentDomain(forName: "QueryConfigStoreTests")
    }

    func testLoadReturnsPresetsWhenNothingSaved() {
        let store = QueryConfigStore(defaults: defaults)

        let queries = store.load()

        XCTAssertEqual(queries.map(\.name), ["レビュー依頼", "自分のPR", "アサインissue"])
        XCTAssertEqual(queries[0].searchQuery, "is:open is:pr review-requested:@me")
        XCTAssertEqual(queries[1].searchQuery, "is:open is:pr author:@me")
        XCTAssertEqual(queries[2].searchQuery, "is:open is:issue assignee:@me")
        XCTAssertEqual(queries, store.load(), "プリセットのidは呼び出しごとに変わらない(差分検出が壊れるため)")
    }

    func testSaveThenLoadRoundTrips() {
        let store = QueryConfigStore(defaults: defaults)
        let custom = [TestData.query(name: "レビュー待ち", searchQuery: "is:open is:pr review-requested:@me label:need_review")]

        store.save(custom)

        XCTAssertEqual(store.load(), custom)
    }

    func testConfigCodableRoundTrip() throws {
        var query = TestData.query()
        query.hostID = UUID(uuidString: "AAAAAAAA-0000-4000-8000-000000000001")!
        query.channelID = UUID(uuidString: "CCCCCCCC-0000-4000-8000-000000000001")!

        let data = try JSONEncoder().encode(query)
        let decoded = try JSONDecoder().decode(QueryConfig.self, from: data)

        XCTAssertEqual(decoded, query)
    }

    func testEncodingOmitsRetiredVisibilityFlag() throws {
        let data = try JSONEncoder().encode(TestData.query())
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])

        XCTAssertNil(json["isVisible"])
    }

    func testDecodingLegacyJSONIgnoresRetiredKeysAndFillsDefaults() throws {
        // 旧形式の保存データに残る表示・通知トグルやsymbolNameは読み飛ばす
        let legacy = #"""
        {"id": "00000000-0000-0000-0000-000000000001", "name": "旧クエリ",
         "query": "is:open is:pr author:@me", "symbolName": "flag",
         "isVisible": false,
         "notifyOnNewMatch": true, "notifyOnCIChange": false,
         "notifyOnReviewDecision": false, "includeInBadge": true}
        """#

        let decoded = try JSONDecoder().decode(QueryConfig.self, from: Data(legacy.utf8))

        XCTAssertEqual(decoded.name, "旧クエリ")
        XCTAssertNil(decoded.hostID, "hostIDなしの旧データはgithub.com(nil)扱い")
        XCTAssertEqual(decoded.channelID, ChannelConfig.mutedChannel.id,
                       "channelIDなしの旧データ(旧・未所属)は通知なしチャンネルへ移行")
    }

    func testDecodingJSONWithoutRetiredToggleKeys() throws {
        // Phase 16以降の保存データには通知3トグル・バッジトグルのキーがない
        let json = #"""
        {"id": "00000000-0000-0000-0000-000000000001", "name": "新形式",
         "query": "is:open is:pr author:@me"}
        """#

        let decoded = try JSONDecoder().decode(QueryConfig.self, from: Data(json.utf8))

        XCTAssertEqual(decoded.name, "新形式")
        XCTAssertEqual(decoded.channelID, ChannelConfig.mutedChannel.id)
    }

    func testDecodingNullChannelIDFallsBackToMutedChannel() throws {
        // Phase 16の未所属クエリは channelID: null で保存されている
        let json = #"""
        {"id": "00000000-0000-0000-0000-000000000001", "name": "旧・未所属",
         "query": "is:open is:pr author:@me", "channelID": null}
        """#

        let decoded = try JSONDecoder().decode(QueryConfig.self, from: Data(json.utf8))

        XCTAssertEqual(decoded.channelID, ChannelConfig.mutedChannel.id)
    }

    func testPresetsChannelAffiliation() {
        let presets = QueryConfigStore.presets

        XCTAssertEqual(presets[0].channelID, ChannelConfig.defaultChannel.id, "レビュー依頼はデフォルトチャンネル所属")
        XCTAssertEqual(presets[1].channelID, ChannelConfig.mutedChannel.id, "自分のPRは通知なしチャンネル所属")
        XCTAssertEqual(presets[2].channelID, ChannelConfig.mutedChannel.id, "アサインissueは通知なしチャンネル所属")
    }

}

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
        let section = TestData.section(notifyCI: false, badge: false)

        let data = try JSONEncoder().encode(section)
        let decoded = try JSONDecoder().decode(SectionConfig.self, from: data)

        XCTAssertEqual(decoded, section)
    }
}

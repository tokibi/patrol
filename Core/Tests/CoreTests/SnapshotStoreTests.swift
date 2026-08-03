import Foundation
import XCTest
import Core

@MainActor
final class SnapshotStoreTests: XCTestCase {
    private var defaults: UserDefaults!

    override func setUp() {
        super.setUp()
        defaults = UserDefaults(suiteName: "SnapshotStoreTests")!
        defaults.removePersistentDomain(forName: "SnapshotStoreTests")
    }

    func testLoadReturnsNilWhenNothingSaved() {
        XCTAssertNil(SnapshotStore(defaults: defaults).load())
    }

    func testLoadReturnsNilForCorruptedData() {
        defaults.set(Data("not json".utf8), forKey: "snapshot.v1")

        XCTAssertNil(SnapshotStore(defaults: defaults).load())
    }

    func testRoundTripPreservesRichPullRequestSnapshot() {
        // 保存対象は再起動時の即時表示に使うため、実行中の主要フィールド(check・reviewer・
        // label・latestComment)が復元できることを担保する
        let comment = LatestComment(
            id: "IC_1", author: "alice", excerpt: "nice",
            url: URL(string: "https://github.com/o/r/pull/1#issuecomment-1"),
            isMine: false, createdAt: Date(timeIntervalSince1970: 1_700_000_100)
        )
        let pr = PullRequest(
            id: "PR_1",
            title: "Fix",
            url: URL(string: "https://github.com/o/r/pull/1")!,
            repository: "o/r",
            number: 1,
            updatedAt: Date(timeIntervalSince1970: 1_700_000_000),
            isDraft: false,
            ciState: .failure,
            checks: [
                PullRequest.Check(name: "build", state: .failure, url: nil),
                PullRequest.Check(name: "lint", state: .success, url: nil),
            ],
            checksTotalCount: 2,
            reviewDecision: .changesRequested,
            reviewers: [
                PullRequest.Reviewer(login: "bob", avatarURL: nil, state: .changesRequested),
            ],
            labels: [LabelTag(name: "bug", colorHex: "ff0000")],
            latestComment: comment
        )
        let issue = Issue(
            id: "I_1", title: "Broken",
            url: URL(string: "https://github.com/o/r/issues/9")!,
            repository: "o/r", number: 9,
            updatedAt: Date(timeIntervalSince1970: 1_700_000_050)
        )
        let snapshot = Snapshot(
            queries: [
                QuerySnapshot(
                    id: UUID(uuidString: "00000000-0000-0000-0000-000000000001")!,
                    items: [.pullRequest(pr), .issue(issue)],
                    errorMessage: nil
                ),
            ],
            hostIssues: [
                HostIssue(hostID: UUID(uuidString: "9DA9DE28-0001-4000-8000-000000000001")!,
                          hostname: "github.com", message: "接続エラー"),
            ]
        )

        let store = SnapshotStore(defaults: defaults)
        store.save(snapshot)
        let loaded = SnapshotStore(defaults: defaults).load()

        XCTAssertEqual(loaded, snapshot, "PR/issue/hostIssueを含むSnapshotがそのまま復元される")
    }

    func testClearRemovesEverything() {
        let store = SnapshotStore(defaults: defaults)
        store.save(Snapshot(queries: [], hostIssues: []))

        store.clear()

        XCTAssertNil(store.load())
    }
}

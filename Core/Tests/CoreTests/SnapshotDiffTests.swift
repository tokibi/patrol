import Foundation
import XCTest
import Core

final class SnapshotDiffTests: XCTestCase {
    struct Case {
        let name: String
        let old: Snapshot?
        let new: Snapshot
        let expected: [Event]
    }

    // 全ケース共通のクエリ定義(トグルは全ON。選別はNotifierの責務)
    private static let sec = TestData.query()
    private static let secID = sec.id
    private static let configs = [sec]

    private func query(_ items: [WorkItem]) -> QuerySnapshot {
        TestData.querySnapshot(id: Self.secID, items: items)
    }

    func testEventDetectionTable() {
        let sec = Self.sec
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let issueB = WorkItem.issue(TestData.issue(id: "B"))

        let cases: [Case] = [
            Case(
                name: "初回(old nil)はイベントなし",
                old: nil,
                new: TestData.snapshot(queries: [query([prA])]),
                expected: []
            ),
            Case(
                name: "新しいマッチ(PR)で発火",
                old: TestData.snapshot(queries: [query([])]),
                new: TestData.snapshot(queries: [query([prA])]),
                expected: [.newMatch(query: sec, item: prA)]
            ),
            Case(
                name: "新しいマッチ(issue)でも発火",
                old: TestData.snapshot(queries: [query([prA])]),
                new: TestData.snapshot(queries: [query([prA, issueB])]),
                expected: [.newMatch(query: sec, item: issueB)]
            ),
            Case(
                name: "既存アイテムでは発火しない",
                old: TestData.snapshot(queries: [query([prA])]),
                new: TestData.snapshot(queries: [query([prA])]),
                expected: []
            ),
            Case(
                name: "oldに存在しないクエリはイベントなし(新規/定義変更直後の抑制)",
                old: TestData.snapshot(queries: []),
                new: TestData.snapshot(queries: [query([prA])]),
                expected: []
            ),
            Case(
                name: "CI: success→failure で ciFailed",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .success))])]),
                new: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .failure))])]),
                expected: [.ciFailed(query: sec, pr: TestData.pr(id: "M", ci: .failure))]
            ),
            Case(
                name: "CI: pending→failure でも ciFailed",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .pending))])]),
                new: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .failure))])]),
                expected: [.ciFailed(query: sec, pr: TestData.pr(id: "M", ci: .failure))]
            ),
            Case(
                name: "CI: failure→success で ciRecovered",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .failure))])]),
                new: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .success))])]),
                expected: [.ciRecovered(query: sec, pr: TestData.pr(id: "M", ci: .success))]
            ),
            Case(
                name: "CI: pending→success は発火しない",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .pending))])]),
                new: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .success))])]),
                expected: []
            ),
            Case(
                name: "レビュー: →approved / →changesRequested で発火、変化なしは発火しない",
                old: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", review: .reviewRequired)),
                    .pullRequest(TestData.pr(id: "N", review: .none)),
                    .pullRequest(TestData.pr(id: "O", review: .approved)),
                ])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", review: .approved)),
                    .pullRequest(TestData.pr(id: "N", review: .changesRequested)),
                    .pullRequest(TestData.pr(id: "O", review: .approved)),
                ])]),
                expected: [
                    .reviewApproved(query: sec, pr: TestData.pr(id: "M", review: .approved)),
                    .changesRequested(query: sec, pr: TestData.pr(id: "N", review: .changesRequested)),
                ]
            ),
            Case(
                name: "oldにない新規PRはCI/レビューイベントを発火しない(newMatchのみ)",
                old: TestData.snapshot(queries: [query([])]),
                new: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M", ci: .failure, review: .approved))])]),
                expected: [.newMatch(query: sec, item: .pullRequest(TestData.pr(id: "M", ci: .failure, review: .approved)))]
            ),
            Case(
                name: "コメント: 会話コメントのid変化(nil→C1含む)で発火",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M"))])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1"))),
                ])]),
                expected: [.newComment(
                    query: sec,
                    item: .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1"))),
                    comment: TestData.latestComment(id: "C1")
                )]
            ),
            Case(
                name: "コメント: COMMENTEDレビューのid変化でも発火",
                old: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", commentedReview: TestData.latestComment(id: "R1"))),
                ])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", commentedReview: TestData.latestComment(id: "R2"))),
                ])]),
                expected: [.newComment(
                    query: sec,
                    item: .pullRequest(TestData.pr(id: "M", commentedReview: TestData.latestComment(id: "R2"))),
                    comment: TestData.latestComment(id: "R2")
                )]
            ),
            Case(
                name: "コメント: 両ストリーム同時変化はcreatedAtの新しい方の1件だけ",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M"))])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(
                        id: "M",
                        comment: TestData.latestComment(id: "C1", createdAt: 1_700_000_100),
                        commentedReview: TestData.latestComment(id: "R1", createdAt: 1_700_000_200)
                    )),
                ])]),
                expected: [.newComment(
                    query: sec,
                    item: .pullRequest(TestData.pr(
                        id: "M",
                        comment: TestData.latestComment(id: "C1", createdAt: 1_700_000_100),
                        commentedReview: TestData.latestComment(id: "R1", createdAt: 1_700_000_200)
                    )),
                    comment: TestData.latestComment(id: "R1", createdAt: 1_700_000_200)
                )]
            ),
            Case(
                name: "コメント: 自分のコメント(isMine)では発火しない",
                old: TestData.snapshot(queries: [query([.pullRequest(TestData.pr(id: "M"))])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1", isMine: true))),
                ])]),
                expected: []
            ),
            Case(
                name: "コメント: 新規アイテムはnewMatchのみ(コメント付きでも)",
                old: TestData.snapshot(queries: [query([])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1"))),
                ])]),
                expected: [.newMatch(
                    query: sec,
                    item: .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1")))
                )]
            ),
            Case(
                name: "コメント: 変化なし・消えた(X→nil)は発火しない",
                old: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1"))),
                    .pullRequest(TestData.pr(id: "N", comment: TestData.latestComment(id: "C2"))),
                ])]),
                new: TestData.snapshot(queries: [query([
                    .pullRequest(TestData.pr(id: "M", comment: TestData.latestComment(id: "C1"))),
                    .pullRequest(TestData.pr(id: "N")),
                ])]),
                expected: []
            ),
            Case(
                name: "コメント: issueの会話コメントでも発火",
                old: TestData.snapshot(queries: [query([.issue(TestData.issue(id: "B"))])]),
                new: TestData.snapshot(queries: [query([
                    .issue(TestData.issue(id: "B", comment: TestData.latestComment(id: "C3", author: "dave"))),
                ])]),
                expected: [.newComment(
                    query: sec,
                    item: .issue(TestData.issue(id: "B", comment: TestData.latestComment(id: "C3", author: "dave"))),
                    comment: TestData.latestComment(id: "C3", author: "dave")
                )]
            ),
        ]

        for c in cases {
            XCTAssertEqual(
                SnapshotDiff.events(old: c.old, new: c.new, configs: Self.configs),
                c.expected,
                c.name
            )
        }
    }

    func testConfigsMissingForQuerySkipsIt() {
        let orphan = TestData.querySnapshot(
            id: UUID(uuidString: "00000000-0000-0000-0000-00000000FFFF")!,
            items: [.pullRequest(TestData.pr(id: "A"))]
        )
        let events = SnapshotDiff.events(
            old: TestData.snapshot(queries: [TestData.querySnapshot(id: orphan.id, items: [])]),
            new: TestData.snapshot(queries: [orphan]),
            configs: Self.configs
        )
        XCTAssertEqual(events, [], "configsに定義がないクエリは無視する")
    }
}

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

    // 全ケース共通のセクション定義(トグルは全ON。フィルタはNotifierの責務)
    private static let sec = TestData.section()
    private static let secID = sec.id
    private static let configs = [sec]

    private func section(_ items: [WorkItem]) -> SectionSnapshot {
        TestData.sectionSnapshot(id: Self.secID, items: items)
    }

    func testEventDetectionTable() {
        let sec = Self.sec
        let prA = WorkItem.pullRequest(TestData.pr(id: "A"))
        let issueB = WorkItem.issue(TestData.issue(id: "B"))
        let notifX = TestData.notification(id: "X")

        let cases: [Case] = [
            Case(
                name: "初回(old nil)はイベントなし",
                old: nil,
                new: TestData.snapshot(sections: [section([prA])], notifications: [notifX]),
                expected: []
            ),
            Case(
                name: "新しいマッチ(PR)で発火",
                old: TestData.snapshot(sections: [section([])]),
                new: TestData.snapshot(sections: [section([prA])]),
                expected: [.newMatch(section: sec, item: prA)]
            ),
            Case(
                name: "新しいマッチ(issue)でも発火",
                old: TestData.snapshot(sections: [section([prA])]),
                new: TestData.snapshot(sections: [section([prA, issueB])]),
                expected: [.newMatch(section: sec, item: issueB)]
            ),
            Case(
                name: "既存アイテムでは発火しない",
                old: TestData.snapshot(sections: [section([prA])]),
                new: TestData.snapshot(sections: [section([prA])]),
                expected: []
            ),
            Case(
                name: "oldに存在しないセクションはイベントなし(新規/定義変更直後の抑制)",
                old: TestData.snapshot(sections: []),
                new: TestData.snapshot(sections: [section([prA])]),
                expected: []
            ),
            Case(
                name: "CI: success→failure で ciFailed",
                old: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .success))])]),
                new: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .failure))])]),
                expected: [.ciFailed(section: sec, pr: TestData.pr(id: "M", ci: .failure))]
            ),
            Case(
                name: "CI: pending→failure でも ciFailed",
                old: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .pending))])]),
                new: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .failure))])]),
                expected: [.ciFailed(section: sec, pr: TestData.pr(id: "M", ci: .failure))]
            ),
            Case(
                name: "CI: failure→success で ciRecovered",
                old: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .failure))])]),
                new: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .success))])]),
                expected: [.ciRecovered(section: sec, pr: TestData.pr(id: "M", ci: .success))]
            ),
            Case(
                name: "CI: pending→success は発火しない",
                old: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .pending))])]),
                new: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .success))])]),
                expected: []
            ),
            Case(
                name: "レビュー: →approved / →changesRequested で発火、変化なしは発火しない",
                old: TestData.snapshot(sections: [section([
                    .pullRequest(TestData.pr(id: "M", review: .reviewRequired)),
                    .pullRequest(TestData.pr(id: "N", review: .none)),
                    .pullRequest(TestData.pr(id: "O", review: .approved)),
                ])]),
                new: TestData.snapshot(sections: [section([
                    .pullRequest(TestData.pr(id: "M", review: .approved)),
                    .pullRequest(TestData.pr(id: "N", review: .changesRequested)),
                    .pullRequest(TestData.pr(id: "O", review: .approved)),
                ])]),
                expected: [
                    .reviewApproved(section: sec, pr: TestData.pr(id: "M", review: .approved)),
                    .changesRequested(section: sec, pr: TestData.pr(id: "N", review: .changesRequested)),
                ]
            ),
            Case(
                name: "oldにない新規PRはCI/レビューイベントを発火しない(newMatchのみ)",
                old: TestData.snapshot(sections: [section([])]),
                new: TestData.snapshot(sections: [section([.pullRequest(TestData.pr(id: "M", ci: .failure, review: .approved))])]),
                expected: [.newMatch(section: sec, item: .pullRequest(TestData.pr(id: "M", ci: .failure, review: .approved)))]
            ),
            Case(
                name: "新着通知で発火、既存では発火しない",
                old: TestData.snapshot(notifications: [notifX]),
                new: TestData.snapshot(notifications: [notifX, TestData.notification(id: "Y")]),
                expected: [.newNotification(TestData.notification(id: "Y"))]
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

    func testConfigsMissingForSectionSkipsIt() {
        let orphan = TestData.sectionSnapshot(
            id: UUID(uuidString: "00000000-0000-0000-0000-00000000FFFF")!,
            items: [.pullRequest(TestData.pr(id: "A"))]
        )
        let events = SnapshotDiff.events(
            old: TestData.snapshot(sections: [TestData.sectionSnapshot(id: orphan.id, items: [])]),
            new: TestData.snapshot(sections: [orphan]),
            configs: Self.configs
        )
        XCTAssertEqual(events, [], "configsに定義がないセクションは無視する")
    }
}

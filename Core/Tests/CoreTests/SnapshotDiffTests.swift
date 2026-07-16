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

    func testEventDetectionTable() {
        let prA = TestData.pr(id: "A")
        let notifX = TestData.notification(id: "X")

        let cases: [Case] = [
            Case(
                name: "初回(old nil)はイベントなし",
                old: nil,
                new: TestData.snapshot(
                    reviewRequested: [prA],
                    myPRs: [TestData.pr(id: "M", ci: .failure)],
                    notifications: [notifX]
                ),
                expected: []
            ),
            Case(
                name: "新しいレビュー依頼で発火",
                old: TestData.snapshot(),
                new: TestData.snapshot(reviewRequested: [prA]),
                expected: [.newReviewRequest(prA)]
            ),
            Case(
                name: "既存のレビュー依頼では発火しない",
                old: TestData.snapshot(reviewRequested: [prA]),
                new: TestData.snapshot(reviewRequested: [prA]),
                expected: []
            ),
            Case(
                name: "CI: success→failure で ciFailed",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure)]),
                expected: [.ciFailed(TestData.pr(id: "M", ci: .failure))]
            ),
            Case(
                name: "CI: pending→failure でも ciFailed(失敗に気づくことが目的)",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .pending)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure)]),
                expected: [.ciFailed(TestData.pr(id: "M", ci: .failure))]
            ),
            Case(
                name: "CI: failure→success で ciRecovered",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)]),
                expected: [.ciRecovered(TestData.pr(id: "M", ci: .success))]
            ),
            Case(
                name: "CI: error→success で ciRecovered",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .error)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)]),
                expected: [.ciRecovered(TestData.pr(id: "M", ci: .success))]
            ),
            Case(
                name: "CI: pending→success は発火しない",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .pending)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)]),
                expected: []
            ),
            Case(
                name: "CI: failure→failure は発火しない",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure)]),
                expected: []
            ),
            Case(
                name: "レビュー: →approved で reviewApproved",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", review: .reviewRequired)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", review: .approved)]),
                expected: [.reviewApproved(TestData.pr(id: "M", review: .approved))]
            ),
            Case(
                name: "レビュー: →changesRequested で changesRequested",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", review: .none)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", review: .changesRequested)]),
                expected: [.changesRequested(TestData.pr(id: "M", review: .changesRequested))]
            ),
            Case(
                name: "レビュー: approved→approved は発火しない",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", review: .approved)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", review: .approved)]),
                expected: []
            ),
            Case(
                name: "oldにない新規PRはCI/レビューイベントを発火しない",
                old: TestData.snapshot(myPRs: []),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure, review: .approved)]),
                expected: []
            ),
            Case(
                name: "CIとレビューが同時に変化したら両方発火",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success, review: .none)]),
                new: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .failure, review: .changesRequested)]),
                expected: [
                    .ciFailed(TestData.pr(id: "M", ci: .failure, review: .changesRequested)),
                    .changesRequested(TestData.pr(id: "M", ci: .failure, review: .changesRequested)),
                ]
            ),
            Case(
                name: "新着通知で発火",
                old: TestData.snapshot(),
                new: TestData.snapshot(notifications: [notifX]),
                expected: [.newNotification(notifX)]
            ),
            Case(
                name: "既存の通知では発火しない",
                old: TestData.snapshot(notifications: [notifX]),
                new: TestData.snapshot(notifications: [notifX]),
                expected: []
            ),
            Case(
                name: "複合: レビュー依頼→myPRs→通知の順で並ぶ",
                old: TestData.snapshot(myPRs: [TestData.pr(id: "M", ci: .success)]),
                new: TestData.snapshot(
                    reviewRequested: [prA],
                    myPRs: [TestData.pr(id: "M", ci: .failure)],
                    notifications: [notifX]
                ),
                expected: [
                    .newReviewRequest(prA),
                    .ciFailed(TestData.pr(id: "M", ci: .failure)),
                    .newNotification(notifX),
                ]
            ),
        ]

        for c in cases {
            XCTAssertEqual(SnapshotDiff.events(old: c.old, new: c.new), c.expected, c.name)
        }
    }
}

import Foundation
import XCTest
import Core

/// 以降のタスクのテストで使い回す共通ファクトリ。全引数にデフォルト値を持つ。
enum TestData {
    static func pr(
        id: String = "PR_1",
        title: String = "Fix the bug",
        repository: String = "octocat/hello",
        number: Int = 12,
        isDraft: Bool = false,
        ci: PullRequest.CIState = .none,
        checks: [PullRequest.Check] = [],
        review: PullRequest.ReviewDecision = .none,
        comment: LatestComment? = nil,
        commentedReview: LatestComment? = nil
    ) -> PullRequest {
        PullRequest(
            id: id,
            title: title,
            url: URL(string: "https://github.com/\(repository)/pull/\(number)")!,
            repository: repository,
            number: number,
            updatedAt: Date(timeIntervalSince1970: 1_700_000_000),
            isDraft: isDraft,
            ciState: ci,
            checks: checks,
            checksTotalCount: checks.count,
            reviewDecision: review,
            latestComment: comment,
            latestCommentedReview: commentedReview
        )
    }

    static func issue(
        id: String = "I_1",
        title: String = "Something is broken",
        repository: String = "octocat/hello",
        number: Int = 34,
        comment: LatestComment? = nil
    ) -> Issue {
        Issue(
            id: id,
            title: title,
            url: URL(string: "https://github.com/\(repository)/issues/\(number)")!,
            repository: repository,
            number: number,
            updatedAt: Date(timeIntervalSince1970: 1_700_000_000),
            latestComment: comment
        )
    }

    static func latestComment(
        id: String = "IC_1",
        author: String = "alice",
        excerpt: String = "nice work",
        isMine: Bool = false,
        createdAt: TimeInterval = 1_700_000_100
    ) -> LatestComment {
        LatestComment(
            id: id,
            author: author,
            excerpt: excerpt,
            url: URL(string: "https://github.com/octocat/hello/pull/12#issuecomment-\(id)"),
            isMine: isMine,
            createdAt: Date(timeIntervalSince1970: createdAt)
        )
    }

    static func query(
        id: UUID = UUID(uuidString: "00000000-0000-0000-0000-000000000001")!,
        name: String = "レビュー待ち",
        searchQuery: String = "is:open is:pr review-requested:@me",
        hostID: UUID? = nil,
        channelID: UUID = ChannelConfig.mutedChannel.id
    ) -> QueryConfig {
        QueryConfig(
            id: id,
            name: name,
            searchQuery: searchQuery,
            hostID: hostID,
            channelID: channelID
        )
    }

    static func snapshot(queries: [QuerySnapshot] = []) -> Snapshot {
        Snapshot(queries: queries)
    }

    static func querySnapshot(
        id: UUID = UUID(uuidString: "00000000-0000-0000-0000-000000000001")!,
        items: [WorkItem] = [],
        errorMessage: String? = nil
    ) -> QuerySnapshot {
        QuerySnapshot(id: id, items: items, errorMessage: errorMessage)
    }
}

final class ModelsTests: XCTestCase {
    func testIsCIFailingIsTrueForFailureAndError() {
        XCTAssertTrue(TestData.pr(ci: .failure).isCIFailing)
        XCTAssertTrue(TestData.pr(ci: .error).isCIFailing)
    }

    func testIsCIFailingIsFalseForNonFailingStates() {
        XCTAssertFalse(TestData.pr(ci: .success).isCIFailing)
        XCTAssertFalse(TestData.pr(ci: .pending).isCIFailing)
        XCTAssertFalse(TestData.pr(ci: .expected).isCIFailing)
        XCTAssertFalse(TestData.pr(ci: .none).isCIFailing)
    }

    func testCIStateRawValuesMatchGraphQLEnums() {
        XCTAssertEqual(PullRequest.CIState(rawValue: "SUCCESS"), .success)
        XCTAssertEqual(PullRequest.CIState(rawValue: "FAILURE"), .failure)
        XCTAssertEqual(PullRequest.CIState(rawValue: "PENDING"), .pending)
        XCTAssertEqual(PullRequest.CIState(rawValue: "ERROR"), .error)
        XCTAssertEqual(PullRequest.CIState(rawValue: "EXPECTED"), .expected)
    }

    func testReviewDecisionRawValuesMatchGraphQLEnums() {
        XCTAssertEqual(PullRequest.ReviewDecision(rawValue: "APPROVED"), .approved)
        XCTAssertEqual(PullRequest.ReviewDecision(rawValue: "CHANGES_REQUESTED"), .changesRequested)
        XCTAssertEqual(PullRequest.ReviewDecision(rawValue: "REVIEW_REQUIRED"), .reviewRequired)
    }

    func testCheckStateFromCheckRunUsesConclusionOnlyWhenCompleted() {
        typealias State = PullRequest.Check.State
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "SUCCESS"), .success)
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "FAILURE"), .failure)
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "TIMED_OUT"), .failure)
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "STARTUP_FAILURE"), .failure)
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "ACTION_REQUIRED"), .failure,
                       "対応が必要な結末は失敗に寄せる(色=要行動)")
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "CANCELLED"), .cancelled)
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "SKIPPED"), .skipped)
        XCTAssertEqual(State(checkRunStatus: "COMPLETED", conclusion: "NEUTRAL"), .skipped)
        // 未完了はconclusionがまだ無い(信用しない)
        XCTAssertEqual(State(checkRunStatus: "IN_PROGRESS", conclusion: nil), .pending)
        XCTAssertEqual(State(checkRunStatus: "QUEUED", conclusion: nil), .pending)
        XCTAssertEqual(State(checkRunStatus: nil, conclusion: "SUCCESS"), .pending)
    }

    func testCheckStateFromStatusContext() {
        typealias State = PullRequest.Check.State
        XCTAssertEqual(State(statusContextState: "SUCCESS"), .success)
        XCTAssertEqual(State(statusContextState: "FAILURE"), .failure)
        XCTAssertEqual(State(statusContextState: "ERROR"), .failure)
        XCTAssertEqual(State(statusContextState: "PENDING"), .pending)
        XCTAssertEqual(State(statusContextState: "EXPECTED"), .pending)
        XCTAssertEqual(State(statusContextState: nil), .pending)
    }
}

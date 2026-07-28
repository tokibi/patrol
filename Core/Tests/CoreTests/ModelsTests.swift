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

    static func notification(
        id: String = "N_1",
        hostID: UUID = GitHubHost.dotCom.id,
        title: String = "You were mentioned",
        repository: String = "octocat/hello",
        reason: String = "mention",
        updatedAt: Date = Date(timeIntervalSince1970: 1_700_000_000),
        webURL: URL? = URL(string: "https://github.com/octocat/hello/pull/12"),
        latestCommentURL: URL? = nil
    ) -> NotificationItem {
        NotificationItem(
            threadID: id,
            hostID: hostID,
            title: title,
            repository: repository,
            reason: reason,
            updatedAt: updatedAt,
            webURL: webURL,
            latestCommentURL: latestCommentURL
        )
    }

    static func section(
        id: UUID = UUID(uuidString: "00000000-0000-0000-0000-000000000001")!,
        name: String = "レビュー待ち",
        query: String = "is:open is:pr review-requested:@me",
        hostID: UUID? = nil,
        channelID: UUID = ChannelConfig.mutedChannel.id
    ) -> SectionConfig {
        SectionConfig(
            id: id,
            name: name,
            query: query,
            hostID: hostID,
            channelID: channelID
        )
    }

    static func snapshot(
        sections: [SectionSnapshot] = [],
        notifications: [NotificationItem] = []
    ) -> Snapshot {
        Snapshot(sections: sections, notifications: notifications)
    }

    static func sectionSnapshot(
        id: UUID = UUID(uuidString: "00000000-0000-0000-0000-000000000001")!,
        items: [WorkItem] = [],
        errorMessage: String? = nil
    ) -> SectionSnapshot {
        SectionSnapshot(id: id, items: items, errorMessage: errorMessage)
    }
}

final class ModelsTests: XCTestCase {
    func testNotificationIDCombinesHostAndThread() {
        let ghesID = UUID(uuidString: "AAAAAAAA-0000-4000-8000-000000000001")!
        let dotCom = TestData.notification(id: "42")
        let ghes = TestData.notification(id: "42", hostID: ghesID)

        XCTAssertNotEqual(dotCom.id, ghes.id, "ホストが違えば同じthread idでも衝突しない")
        XCTAssertEqual(dotCom.threadID, "42")
        XCTAssertEqual(dotCom.hostID, GitHubHost.dotCom.id, "デフォルトはgithub.com帰属")
        XCTAssertEqual(ghes.id, "\(ghesID.uuidString):42")
    }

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
}

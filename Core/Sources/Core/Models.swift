import Foundation

public struct PullRequest: Equatable, Identifiable, Sendable {
    /// GraphQLの `StatusState` に対応。rawValueはデコードに使う。
    public enum CIState: String, Sendable {
        case success = "SUCCESS"
        case failure = "FAILURE"
        case pending = "PENDING"
        case error = "ERROR"
        case expected = "EXPECTED"
        case none = "NONE"
    }

    /// GraphQLの `PullRequestReviewDecision` に対応。
    public enum ReviewDecision: String, Sendable {
        case approved = "APPROVED"
        case changesRequested = "CHANGES_REQUESTED"
        case reviewRequired = "REVIEW_REQUIRED"
        case none = "NONE"
    }

    public let id: String
    public let title: String
    public let url: URL
    /// "owner/name" 形式
    public let repository: String
    public let number: Int
    public let updatedAt: Date
    public let isDraft: Bool
    public let ciState: CIState
    public let reviewDecision: ReviewDecision

    public var isCIFailing: Bool {
        ciState == .failure || ciState == .error
    }

    public init(
        id: String,
        title: String,
        url: URL,
        repository: String,
        number: Int,
        updatedAt: Date,
        isDraft: Bool,
        ciState: CIState,
        reviewDecision: ReviewDecision
    ) {
        self.id = id
        self.title = title
        self.url = url
        self.repository = repository
        self.number = number
        self.updatedAt = updatedAt
        self.isDraft = isDraft
        self.ciState = ciState
        self.reviewDecision = reviewDecision
    }
}

public struct Issue: Equatable, Identifiable, Sendable {
    public let id: String
    public let title: String
    public let url: URL
    /// "owner/name" 形式
    public let repository: String
    public let number: Int
    public let updatedAt: Date

    public init(
        id: String,
        title: String,
        url: URL,
        repository: String,
        number: Int,
        updatedAt: Date
    ) {
        self.id = id
        self.title = title
        self.url = url
        self.repository = repository
        self.number = number
        self.updatedAt = updatedAt
    }
}

public struct NotificationItem: Equatable, Identifiable, Sendable {
    public let id: String
    public let title: String
    /// "owner/name" 形式
    public let repository: String
    /// mention / review_requested など GitHub API の reason 文字列
    public let reason: String
    public let updatedAt: Date
    /// ブラウザで開くURL。導出できない場合はnil(リポジトリトップ等へのフォールバックは表示側で行う)
    public let webURL: URL?

    public init(
        id: String,
        title: String,
        repository: String,
        reason: String,
        updatedAt: Date,
        webURL: URL?
    ) {
        self.id = id
        self.title = title
        self.repository = repository
        self.reason = reason
        self.updatedAt = updatedAt
        self.webURL = webURL
    }
}

/// セクションのアイテム。検索クエリはPRとissueのどちらもマッチしうる。
public enum WorkItem: Equatable, Identifiable, Sendable {
    case pullRequest(PullRequest)
    case issue(Issue)

    public var id: String {
        switch self {
        case let .pullRequest(pr): pr.id
        case let .issue(issue): issue.id
        }
    }

    public var pullRequest: PullRequest? {
        if case let .pullRequest(pr) = self { return pr }
        return nil
    }
}

/// 1回のポーリングで取得した監視対象4種の完全な状態。差分検出の入力になる。
public struct Snapshot: Equatable, Sendable {
    public var reviewRequested: [PullRequest]
    public var myPRs: [PullRequest]
    public var assignedIssues: [Issue]
    public var notifications: [NotificationItem]

    public init(
        reviewRequested: [PullRequest] = [],
        myPRs: [PullRequest] = [],
        assignedIssues: [Issue] = [],
        notifications: [NotificationItem] = []
    ) {
        self.reviewRequested = reviewRequested
        self.myPRs = myPRs
        self.assignedIssues = assignedIssues
        self.notifications = notifications
    }
}

import Foundation

/// PR/issueに付いたラベル。
public struct LabelTag: Equatable, Sendable {
    public let name: String
    /// GitHubのラベル色(#なしの6桁hex)
    public let colorHex: String

    public init(name: String, colorHex: String) {
        self.name = name
        self.colorHex = colorHex
    }
}

/// アイテムに付いた最新コメント1件のスナップショット。新規コメントの差分検出に使う。
/// 会話コメント(IssueComment)とレビュー提出(PullRequestReview)の両ストリームで共用する。
public struct LatestComment: Equatable, Sendable {
    /// コメント/レビューのGraphQL global id。差分検出はこのidの変化で行う
    public let id: String
    public let author: String
    /// bodyTextをクライアント側で切り詰めた抜粋
    public let excerpt: String
    /// コメント位置(アンカー付き)のURL
    public let url: URL?
    /// 自分が書いたか(GraphQLのviewerDidAuthor)。真なら差分検出は発火しない
    public let isMine: Bool
    /// 両ストリームが同時に変化したとき、新しい方を選ぶのに使う
    public let createdAt: Date

    public init(id: String, author: String, excerpt: String, url: URL?, isMine: Bool, createdAt: Date) {
        self.id = id
        self.author = author
        self.excerpt = excerpt
        self.url = url
        self.isMine = isMine
        self.createdAt = createdAt
    }
}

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

    /// PRに関わるレビュワー1人分の状態。
    public struct Reviewer: Equatable, Sendable {
        public enum State: Equatable, Sendable {
            /// レビュー依頼中(再依頼を含む)
            case requested
            case approved
            case changesRequested
            case commented
        }

        public let login: String
        public let avatarURL: URL?
        public let state: State

        public init(login: String, avatarURL: URL?, state: State) {
            self.login = login
            self.avatarURL = avatarURL
            self.state = state
        }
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
    /// レビュー済み(再依頼中を除く)が先、依頼中が後
    public let reviewers: [Reviewer]
    public let labels: [LabelTag]
    /// 会話欄の最新コメント(コメント差分検出用)
    public let latestComment: LatestComment?
    /// 最新のレビュー提出のうちstate=COMMENTEDのもの(まとめコメント・暗黙レビュー)
    public let latestCommentedReview: LatestComment?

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
        reviewDecision: ReviewDecision,
        reviewers: [Reviewer] = [],
        labels: [LabelTag] = [],
        latestComment: LatestComment? = nil,
        latestCommentedReview: LatestComment? = nil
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
        self.reviewers = reviewers
        self.labels = labels
        self.latestComment = latestComment
        self.latestCommentedReview = latestCommentedReview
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
    public let labels: [LabelTag]
    /// 会話欄の最新コメント(コメント差分検出用)
    public let latestComment: LatestComment?

    public init(
        id: String,
        title: String,
        url: URL,
        repository: String,
        number: Int,
        updatedAt: Date,
        labels: [LabelTag] = [],
        latestComment: LatestComment? = nil
    ) {
        self.id = id
        self.title = title
        self.url = url
        self.repository = repository
        self.number = number
        self.updatedAt = updatedAt
        self.labels = labels
        self.latestComment = latestComment
    }
}

public struct NotificationItem: Equatable, Identifiable, Sendable {
    /// REST APIのthread id。既読化APIにはこちらを使う
    public let threadID: String
    /// 取得元ホスト(`GitHubHost.id`)
    public let hostID: UUID
    public let title: String
    /// "owner/name" 形式
    public let repository: String
    /// mention / review_requested など GitHub API の reason 文字列
    public let reason: String
    public let updatedAt: Date
    /// ブラウザで開くURL。導出できない場合はnil(リポジトリトップ等へのフォールバックは表示側で行う)
    public let webURL: URL?
    /// 最新コメントのAPI URL(詳細抜粋の取得元)。ないスレッドはnil
    public let latestCommentURL: URL?
    /// PollingServiceが `latestCommentURL` から充填する詳細(取得失敗時はnil)
    public var commentAuthor: String?
    public var commentExcerpt: String?
    /// コメントアンカー付きのWeb URL。リンクはこちらを優先し、なければ `webURL` へ
    public var commentWebURL: URL?

    /// ホスト間のthread id衝突を排除した一意id
    public var id: String { "\(hostID.uuidString):\(threadID)" }

    public init(
        threadID: String,
        hostID: UUID = GitHubHost.dotCom.id,
        title: String,
        repository: String,
        reason: String,
        updatedAt: Date,
        webURL: URL?,
        latestCommentURL: URL? = nil,
        commentAuthor: String? = nil,
        commentExcerpt: String? = nil,
        commentWebURL: URL? = nil
    ) {
        self.threadID = threadID
        self.hostID = hostID
        self.title = title
        self.repository = repository
        self.reason = reason
        self.updatedAt = updatedAt
        self.webURL = webURL
        self.latestCommentURL = latestCommentURL
        self.commentAuthor = commentAuthor
        self.commentExcerpt = commentExcerpt
        self.commentWebURL = commentWebURL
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

/// あるtickでの1セクションの状態。idは `SectionConfig.id` に対応する。
public struct SectionSnapshot: Equatable, Identifiable, Sendable {
    public let id: UUID
    public var items: [WorkItem]
    /// クエリ不正等、このセクションだけの取得エラー(他セクションは動作継続)
    public var errorMessage: String?

    public init(id: UUID, items: [WorkItem], errorMessage: String? = nil) {
        self.id = id
        self.items = items
        self.errorMessage = errorMessage
    }
}

/// 取得に失敗しているホスト。UIが「前回の内容を表示中」であることを示すのに使う。
public struct HostIssue: Equatable, Identifiable, Sendable {
    public let hostID: UUID
    public let hostname: String
    /// 例: "接続エラー(ghes.example.com)"
    public let message: String

    public var id: UUID { hostID }

    public init(hostID: UUID, hostname: String, message: String) {
        self.hostID = hostID
        self.hostname = hostname
        self.message = message
    }
}

/// 1回のポーリングで取得した監視対象の完全な状態。差分検出の入力になる。
public struct Snapshot: Equatable, Sendable {
    /// セクション定義(configs)の順に並ぶ
    public var sections: [SectionSnapshot]
    public var notifications: [NotificationItem]
    /// このtickで取得に失敗したホスト(hostname順)。該当ホストのセクション・通知は前回値
    public var hostIssues: [HostIssue]

    public init(
        sections: [SectionSnapshot] = [],
        notifications: [NotificationItem] = [],
        hostIssues: [HostIssue] = []
    ) {
        self.sections = sections
        self.notifications = notifications
        self.hostIssues = hostIssues
    }
}

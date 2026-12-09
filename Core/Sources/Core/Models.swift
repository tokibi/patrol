import Foundation

/// PR/issueに付いたラベル。
public struct LabelTag: Equatable, Sendable, Codable {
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
public struct LatestComment: Equatable, Sendable, Codable {
    /// コメント/レビューのGraphQL global id。差分検出はこのidの変化で行う
    public let id: String
    public let author: String
    /// bodyTextをクライアント側で切り詰めた抜粋
    public let excerpt: String
    /// コメント位置(アンカー付き)のURL
    public let url: URL?
    /// 自分が投稿したか(GraphQLのviewerDidAuthor)。真の場合、差分検出は発火しない
    public let isMine: Bool
    /// 両ストリームが同時に変化した場合に、新しい方を選ぶために使う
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

public struct PullRequest: Equatable, Identifiable, Sendable, Codable {
    /// GraphQLの `StatusState` に対応。rawValueはデコードに使う。
    public enum CIState: String, Sendable, Codable {
        case success = "SUCCESS"
        case failure = "FAILURE"
        case pending = "PENDING"
        case error = "ERROR"
        case expected = "EXPECTED"
        case none = "NONE"
    }

    /// GraphQLの `PullRequestReviewDecision` に対応。
    public enum ReviewDecision: String, Sendable, Codable {
        case approved = "APPROVED"
        case changesRequested = "CHANGES_REQUESTED"
        case reviewRequired = "REVIEW_REQUIRED"
        case none = "NONE"
    }

    /// PRの1つのcheck(GitHub ActionsのCheckRun、または外部CIのcommit status)。
    /// ciStateはrollupの集約値を基本とし、全内訳と矛盾する場合のみ補正する。こちらはその内訳
    public struct Check: Equatable, Sendable, Codable {
        /// CheckRun(status+conclusion)とStatusContext(state)の両方をこの5値に正規化する。
        /// 彩色方針(色=要行動)に合わせ、対応が必要な結末はすべてfailureに分類する
        public enum State: String, Equatable, Sendable, Codable {
            case success
            case failure
            case pending
            case skipped
            case cancelled

            /// CheckRunから。未完了(status != COMPLETED)の場合はconclusionがまだ存在しないため、pendingとする
            public init(checkRunStatus: String?, conclusion: String?) {
                guard checkRunStatus == "COMPLETED" else {
                    self = .pending
                    return
                }
                self = switch conclusion {
                case "SUCCESS": .success
                case "FAILURE", "TIMED_OUT", "STARTUP_FAILURE", "ACTION_REQUIRED": .failure
                case "CANCELLED": .cancelled
                default: .skipped  // SKIPPED / NEUTRAL / STALE / 未知
                }
            }

            /// StatusContextから。
            public init(statusContextState: String?) {
                self = switch statusContextState {
                case "SUCCESS": .success
                case "FAILURE", "ERROR": .failure
                default: .pending  // PENDING / EXPECTED / 未知
                }
            }

            /// 一覧の並び順。展開する動機は「どれが失敗したか」であるため、要行動が先頭に来る
            var triageRank: Int {
                switch self {
                case .failure: 0
                case .pending: 1
                case .cancelled: 2
                case .success: 3
                case .skipped: 4
                }
            }
        }

        /// 表示名。GitHub Actions由来は「ワークフロー名 / ジョブ名」、commit statusはcontext
        public let name: String
        public let state: State
        /// ジョブの結果ページ(CheckRunのdetailsUrl / StatusContextのtargetUrl)
        public let url: URL?

        public init(name: String, state: State, url: URL?) {
            self.name = name
            self.state = state
            self.url = url
        }
    }

    /// PRに関わるレビュワー1人分の状態。
    public struct Reviewer: Equatable, Sendable, Codable {
        public enum State: String, Equatable, Sendable, Codable {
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
    /// ciStateの内訳(取得は1PRあたり100件まで)。同じ表示名の過去runを除いた現在のcheck
    public let checks: [Check]
    /// 表示できるcheckと未取得・解釈不能なcheckの合計。checks.countより大きい場合は内訳が欠けている
    public let checksTotalCount: Int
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
        checks: [Check] = [],
        checksTotalCount: Int = 0,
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
        self.checks = checks
        self.checksTotalCount = checksTotalCount
        self.reviewDecision = reviewDecision
        self.reviewers = reviewers
        self.labels = labels
        self.latestComment = latestComment
        self.latestCommentedReview = latestCommentedReview
    }
}

public struct Issue: Equatable, Identifiable, Sendable, Codable {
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

/// クエリのアイテム。検索式はPRとissueのどちらもマッチしうる。
public enum WorkItem: Equatable, Identifiable, Sendable, Codable {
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

    // Codable: 判別子付きJSON({"type": "pullRequest", "value": {...}})。
    // 保存後にケースを追加/リネームすると旧データを復号できなくなるため、キー名は固定する
    private enum CodingKeys: String, CodingKey { case type, value }
    private enum ItemType: String, Codable { case pullRequest, issue }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        switch try container.decode(ItemType.self, forKey: .type) {
        case .pullRequest:
            self = .pullRequest(try container.decode(PullRequest.self, forKey: .value))
        case .issue:
            self = .issue(try container.decode(Issue.self, forKey: .value))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .pullRequest(pr):
            try container.encode(ItemType.pullRequest, forKey: .type)
            try container.encode(pr, forKey: .value)
        case let .issue(issue):
            try container.encode(ItemType.issue, forKey: .type)
            try container.encode(issue, forKey: .value)
        }
    }
}

/// あるtickでの1クエリの状態。idは `QueryConfig.id` に対応する。
public struct QuerySnapshot: Equatable, Identifiable, Sendable, Codable {
    public let id: UUID
    public var items: [WorkItem]
    /// 検索式不正等、このクエリのみの取得エラー(他クエリは動作継続)
    public var errorMessage: String?

    public init(id: UUID, items: [WorkItem], errorMessage: String? = nil) {
        self.id = id
        self.items = items
        self.errorMessage = errorMessage
    }
}

/// 取得に失敗しているホスト。UIが「前回の内容を表示中」であることを示すのに使う。
public struct HostIssue: Equatable, Identifiable, Sendable, Codable {
    public let hostID: UUID
    public let hostname: String
    /// 例: "接続エラー"
    public let message: String

    public var id: UUID { hostID }

    public init(hostID: UUID, hostname: String, message: String) {
        self.hostID = hostID
        self.hostname = hostname
        self.message = message
    }
}

/// 1回のポーリングで取得した監視対象の完全な状態。差分検出の入力になる。
public struct Snapshot: Equatable, Sendable, Codable {
    /// クエリ定義(configs)の順に並ぶ
    public var queries: [QuerySnapshot]
    /// このtickで取得に失敗したホスト(hostname順)。該当ホストのクエリは前回値
    public var hostIssues: [HostIssue]

    public init(
        queries: [QuerySnapshot] = [],
        hostIssues: [HostIssue] = []
    ) {
        self.queries = queries
        self.hostIssues = hostIssues
    }
}

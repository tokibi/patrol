import Foundation

/// タイムラインに記録する1件のイベント。発生元クエリのIDに関連付けられ、チャンネルへの帰属は
/// 表示時にクエリの「現在の」所属で解決する(クエリがチャンネルを移動すると過去の
/// イベントも一緒に移る)。タイトル等の表示値は記録時点で切り出して保持するため、
/// アイテムの後続変化の影響を受けない。
public struct TimelineEvent: Equatable, Identifiable, Sendable, Codable {
    public enum Kind: String, Sendable, Codable {
        case newMatch
        case ciFailed
        case ciRecovered
        case reviewApproved
        case changesRequested
        /// 既知のPR/issueに他人のコメントが付いた(会話・レビュー提出)
        case newComment
        /// 旧・未読になった通知(通知系統は2026-07廃止)。kindを削除すると保存済み配列の
        /// デコードが丸ごと失敗するため、デコード互換のためにのみ残す(行はloadが破棄する)
        case notification
    }

    public let id: UUID
    /// 検知時刻(記録側が付与する。同一tickで検知されたイベントは同時刻になる)
    public let occurredAt: Date
    public let kind: Kind
    /// 発生元クエリ。クエリへの関連付けの導入(2026-07)前の保存データはnilでデコードされ、
    /// loadが破棄する
    public let queryID: UUID?
    public let title: String
    /// "owner/name" 形式
    public let repository: String
    /// 通知由来のイベントはPR/issue番号を持たないためnil
    public let number: Int?
    public let url: URL
    /// 通知由来のイベントのGitHub reason(mention / review_requested 等)。PR/issue系はnil
    public let reason: String?
    /// newComment・通知由来のイベントのコメント投稿者・本文抜粋(未取得はnil)
    public let commentAuthor: String?
    public let commentExcerpt: String?
    /// reviewApproved / changesRequested の際に該当ステートのレビュワーがいる場合は、その先頭のlogin。
    /// 過去データ(この列追加以前)はnil
    public let approvedBy: String?
    /// ciFailed の際の失敗check件数(検知時点)。過去データや取得不能時はnil
    public let failedCheckCount: Int?
    /// アーカイブした時刻。nilは未読を表す。旧保存データにはキーがないためnilで復元される
    public let archivedAt: Date?

    public var isArchived: Bool { archivedAt != nil }

    public init(
        id: UUID,
        occurredAt: Date,
        kind: Kind,
        queryID: UUID?,
        title: String,
        repository: String,
        number: Int?,
        url: URL,
        reason: String? = nil,
        commentAuthor: String? = nil,
        commentExcerpt: String? = nil,
        approvedBy: String? = nil,
        failedCheckCount: Int? = nil,
        archivedAt: Date? = nil
    ) {
        self.id = id
        self.occurredAt = occurredAt
        self.kind = kind
        self.queryID = queryID
        self.title = title
        self.repository = repository
        self.number = number
        self.url = url
        self.reason = reason
        self.commentAuthor = commentAuthor
        self.commentExcerpt = commentExcerpt
        self.approvedBy = approvedBy
        self.failedCheckCount = failedCheckCount
        self.archivedAt = archivedAt
    }

    public func archived(at date: Date) -> TimelineEvent {
        TimelineEvent(
            id: id,
            occurredAt: occurredAt,
            kind: kind,
            queryID: queryID,
            title: title,
            repository: repository,
            number: number,
            url: url,
            reason: reason,
            commentAuthor: commentAuthor,
            commentExcerpt: commentExcerpt,
            approvedBy: approvedBy,
            failedCheckCount: failedCheckCount,
            archivedAt: date
        )
    }

    /// 差分イベントからの変換。発生元クエリのIDに関連付ける
    public static func make(from event: Event, at date: Date, id: UUID = UUID()) -> TimelineEvent {
        switch event {
        case let .newMatch(query, item):
            switch item {
            case let .pullRequest(pr):
                return make(id: id, at: date, kind: .newMatch, query: query, pr: pr)
            case let .issue(issue):
                return TimelineEvent(
                    id: id,
                    occurredAt: date,
                    kind: .newMatch,
                    queryID: query.id,
                    title: issue.title,
                    repository: issue.repository,
                    number: issue.number,
                    url: issue.url
                )
            }
        case let .ciFailed(query, pr):
            return make(
                id: id, at: date, kind: .ciFailed, query: query, pr: pr,
                failedCheckCount: pr.checks.count { $0.state == .failure }
            )
        case let .ciRecovered(query, pr):
            return make(id: id, at: date, kind: .ciRecovered, query: query, pr: pr)
        case let .reviewApproved(query, pr):
            return make(
                id: id, at: date, kind: .reviewApproved, query: query, pr: pr,
                approvedBy: pr.reviewers.first { $0.state == .approved }?.login
            )
        case let .changesRequested(query, pr):
            return make(
                id: id, at: date, kind: .changesRequested, query: query, pr: pr,
                approvedBy: pr.reviewers.first { $0.state == .changesRequested }?.login
            )
        case let .newComment(query, item, comment):
            let (title, repository, number, itemURL): (String, String, Int, URL) = switch item {
            case let .pullRequest(pr): (pr.title, pr.repository, pr.number, pr.url)
            case let .issue(issue): (issue.title, issue.repository, issue.number, issue.url)
            }
            return TimelineEvent(
                id: id,
                occurredAt: date,
                kind: .newComment,
                queryID: query.id,
                title: title,
                repository: repository,
                number: number,
                url: comment.url ?? itemURL,
                commentAuthor: comment.author,
                commentExcerpt: comment.excerpt
            )
        }
    }

    private static func make(
        id: UUID, at date: Date, kind: Kind, query: QueryConfig, pr: PullRequest,
        approvedBy: String? = nil,
        failedCheckCount: Int? = nil
    ) -> TimelineEvent {
        TimelineEvent(
            id: id,
            occurredAt: date,
            kind: kind,
            queryID: query.id,
            title: pr.title,
            repository: pr.repository,
            number: pr.number,
            url: pr.url,
            approvedBy: approvedBy,
            failedCheckCount: failedCheckCount
        )
    }
}

/// アクティビティの表示1行。同じ検知(同時刻・同種・同一アイテム)を複数クエリが
/// 検出した場合は1行に畳み、検出したクエリの現在名を併記する。
public struct TimelineEntry: Equatable, Identifiable, Sendable {
    /// 代表イベント(畳んだ中で保存順の先頭)
    public let event: TimelineEvent
    /// このイベントを検出したクエリの現在名(保存順。同名は1つにまとめる)
    public let queryNames: [String]

    public var id: UUID { event.id }

    public init(event: TimelineEvent, queryNames: [String]) {
        self.event = event
        self.queryNames = queryNames
    }
}

/// タイムライン履歴のUserDefaults永続化。配列は常に新しい順で保持する。
@MainActor
public final class TimelineStore {
    public static let maxEvents = 200

    private static let key = "timeline.v1"
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public func load() -> [TimelineEvent] {
        guard let data = defaults.data(forKey: Self.key),
              let events = try? JSONDecoder().decode([TimelineEvent].self, from: data) else {
            return []
        }
        // 旧形式の残骸は読み込み時に破棄する:
        // - 廃止済み通知系統(2026-07)の行(どのクエリにも属さず表示のみ残るため)
        // - クエリへの関連付けの導入(2026-07)前の行(queryIDがなく、チャンネルを解決できないため)
        return events.filter { $0.kind != .notification && $0.queryID != nil }
    }

    /// 新規イベントを先頭(新しい側)に追加し、上限で切り詰めて保存する。保存後の全体を返す。
    public func append(_ events: [TimelineEvent]) -> [TimelineEvent] {
        let merged = Array((events + load()).prefix(Self.maxEvents))
        save(merged)
        return merged
    }

    /// 指定IDの未読イベントをアーカイブして保存する。イベント自体は削除しない。
    public func archive(ids: Set<UUID>, at date: Date = Date()) -> [TimelineEvent] {
        let archived = load().map { event in
            ids.contains(event.id) && !event.isArchived ? event.archived(at: date) : event
        }
        save(archived)
        return archived
    }

    private func save(_ events: [TimelineEvent]) {
        guard let data = try? JSONEncoder().encode(events) else { return }
        defaults.set(data, forKey: Self.key)
    }
}

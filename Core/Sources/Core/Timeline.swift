import Foundation

/// タイムラインに記録する1件のイベント。表示に必要な値を記録時点で切り出して持つ
/// (クエリの改名・削除やアイテムの後続変化の影響を受けない)。
public struct TimelineEvent: Equatable, Identifiable, Sendable, Codable {
    public enum Kind: String, Sendable, Codable {
        case newMatch
        case ciFailed
        case ciRecovered
        case reviewApproved
        case changesRequested
        /// 既知のPR/issueに他人のコメントが付いた(会話・レビュー提出)
        case newComment
        /// 旧・未読になった通知(通知系統は2026-07廃止。保存済み履歴の表示のためkindを残す)
        case notification
    }

    public let id: UUID
    /// 検知時刻(記録側が付与する)
    public let occurredAt: Date
    public let kind: Kind
    /// 通知由来のイベントはクエリに属さないためnil
    public let queryName: String?
    /// 記録時点の所属チャンネル。通知由来・削除済みチャンネル参照はnil。
    /// スナップショット導入(Phase 17)前の保存データもnilでデコードされる
    public let channelID: UUID?
    /// 記録時点のチャンネル名(改名・削除に耐える)
    public let channelName: String?
    public let title: String
    /// "owner/name" 形式
    public let repository: String
    /// 通知はPR/issue番号を持たないためnil
    public let number: Int?
    public let url: URL
    /// 通知由来のイベントのGitHub reason(mention / review_requested 等)。PR/issue系はnil
    public let reason: String?
    /// 記録時点で取得済みだった最新コメントの投稿者・本文抜粋(通知由来のみ、未取得はnil)
    public let commentAuthor: String?
    public let commentExcerpt: String?

    // 保存キーは旧名(セクション→フィルタ→クエリと改名してきた)のまま。
    // 既存の保存データ(timeline.v1)と互換を保つため、コード上の名前だけを変えている
    private enum CodingKeys: String, CodingKey {
        case id, occurredAt, kind, channelID, channelName, title, repository, number, url
        case reason, commentAuthor, commentExcerpt
        case queryName = "sectionName"
    }

    public init(
        id: UUID,
        occurredAt: Date,
        kind: Kind,
        queryName: String?,
        channelID: UUID? = nil,
        channelName: String? = nil,
        title: String,
        repository: String,
        number: Int?,
        url: URL,
        reason: String? = nil,
        commentAuthor: String? = nil,
        commentExcerpt: String? = nil
    ) {
        self.id = id
        self.occurredAt = occurredAt
        self.kind = kind
        self.queryName = queryName
        self.channelID = channelID
        self.channelName = channelName
        self.title = title
        self.repository = repository
        self.number = number
        self.url = url
        self.reason = reason
        self.commentAuthor = commentAuthor
        self.commentExcerpt = commentExcerpt
    }

    /// 差分イベントからの変換。発生元クエリの所属チャンネルを記録時点の値で
    /// スナップショットする(一覧に無いid=削除済み参照はnil帰属)。
    public static func make(
        from event: Event, at date: Date, channels: [ChannelConfig], id: UUID = UUID()
    ) -> TimelineEvent? {
        func channel(for query: QueryConfig) -> ChannelConfig? {
            channels.first { $0.id == query.channelID }
        }
        switch event {
        case let .newMatch(query, item):
            switch item {
            case let .pullRequest(pr):
                return make(id: id, at: date, kind: .newMatch, query: query, channel: channel(for: query), pr: pr)
            case let .issue(issue):
                let channel = channel(for: query)
                return TimelineEvent(
                    id: id,
                    occurredAt: date,
                    kind: .newMatch,
                    queryName: query.name,
                    channelID: channel?.id,
                    channelName: channel?.name,
                    title: issue.title,
                    repository: issue.repository,
                    number: issue.number,
                    url: issue.url
                )
            }
        case let .ciFailed(query, pr):
            return make(id: id, at: date, kind: .ciFailed, query: query, channel: channel(for: query), pr: pr)
        case let .ciRecovered(query, pr):
            return make(id: id, at: date, kind: .ciRecovered, query: query, channel: channel(for: query), pr: pr)
        case let .reviewApproved(query, pr):
            return make(id: id, at: date, kind: .reviewApproved, query: query, channel: channel(for: query), pr: pr)
        case let .changesRequested(query, pr):
            return make(id: id, at: date, kind: .changesRequested, query: query, channel: channel(for: query), pr: pr)
        case let .newComment(query, item, comment):
            let channel = channel(for: query)
            let (title, repository, number, itemURL): (String, String, Int, URL) = switch item {
            case let .pullRequest(pr): (pr.title, pr.repository, pr.number, pr.url)
            case let .issue(issue): (issue.title, issue.repository, issue.number, issue.url)
            }
            return TimelineEvent(
                id: id,
                occurredAt: date,
                kind: .newComment,
                queryName: query.name,
                channelID: channel?.id,
                channelName: channel?.name,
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
        id: UUID, at date: Date, kind: Kind,
        query: QueryConfig, channel: ChannelConfig?, pr: PullRequest
    ) -> TimelineEvent {
        TimelineEvent(
            id: id,
            occurredAt: date,
            kind: kind,
            queryName: query.name,
            channelID: channel?.id,
            channelName: channel?.name,
            title: pr.title,
            repository: pr.repository,
            number: pr.number,
            url: pr.url
        )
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
        // 廃止済み通知系統(2026-07)の残骸は読み込み時に破棄する。
        // どのチャンネルにも属さないまま表示だけ残り続けるため(200件の自然入れ替わりを
        // 待つ設計だったが、イベントが少ないと長期間残るので破棄に変更)
        return events.filter { $0.kind != .notification }
    }

    /// 新規イベントを先頭(新しい側)に追加し、上限で切り詰めて保存する。保存後の全体を返す。
    public func append(_ events: [TimelineEvent]) -> [TimelineEvent] {
        let merged = Array((events + load()).prefix(Self.maxEvents))
        save(merged)
        return merged
    }

    public func clear() {
        defaults.removeObject(forKey: Self.key)
    }

    private func save(_ events: [TimelineEvent]) {
        guard let data = try? JSONEncoder().encode(events) else { return }
        defaults.set(data, forKey: Self.key)
    }
}

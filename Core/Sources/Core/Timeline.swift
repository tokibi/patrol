import Foundation

/// タイムラインに記録する1件のイベント。表示に必要な値を記録時点で切り出して持つ
/// (セクションの改名・削除やアイテムの後続変化の影響を受けない)。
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
    /// 通知由来のイベントはフィルタに属さないためnil
    public let sectionName: String?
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

    public init(
        id: UUID,
        occurredAt: Date,
        kind: Kind,
        sectionName: String?,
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
        self.sectionName = sectionName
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

    /// 差分イベントからの変換。PR/issue系は発生元フィルタの所属チャンネルを記録時点の値で
    /// スナップショットする(一覧に無いid=削除済み参照はnil帰属)。
    /// `.newNotification` は開き先URLを導出できない場合のみnil(記録しても行動できないため)。
    public static func make(
        from event: Event, at date: Date, channels: [ChannelConfig], id: UUID = UUID()
    ) -> TimelineEvent? {
        func channel(for section: SectionConfig) -> ChannelConfig? {
            channels.first { $0.id == section.channelID }
        }
        switch event {
        case let .newMatch(section, item):
            switch item {
            case let .pullRequest(pr):
                return make(id: id, at: date, kind: .newMatch, section: section, channel: channel(for: section), pr: pr)
            case let .issue(issue):
                let channel = channel(for: section)
                return TimelineEvent(
                    id: id,
                    occurredAt: date,
                    kind: .newMatch,
                    sectionName: section.name,
                    channelID: channel?.id,
                    channelName: channel?.name,
                    title: issue.title,
                    repository: issue.repository,
                    number: issue.number,
                    url: issue.url
                )
            }
        case let .ciFailed(section, pr):
            return make(id: id, at: date, kind: .ciFailed, section: section, channel: channel(for: section), pr: pr)
        case let .ciRecovered(section, pr):
            return make(id: id, at: date, kind: .ciRecovered, section: section, channel: channel(for: section), pr: pr)
        case let .reviewApproved(section, pr):
            return make(id: id, at: date, kind: .reviewApproved, section: section, channel: channel(for: section), pr: pr)
        case let .changesRequested(section, pr):
            return make(id: id, at: date, kind: .changesRequested, section: section, channel: channel(for: section), pr: pr)
        case let .newComment(section, item, comment):
            let channel = channel(for: section)
            let (title, repository, number, itemURL): (String, String, Int, URL) = switch item {
            case let .pullRequest(pr): (pr.title, pr.repository, pr.number, pr.url)
            case let .issue(issue): (issue.title, issue.repository, issue.number, issue.url)
            }
            return TimelineEvent(
                id: id,
                occurredAt: date,
                kind: .newComment,
                sectionName: section.name,
                channelID: channel?.id,
                channelName: channel?.name,
                title: title,
                repository: repository,
                number: number,
                url: comment.url ?? itemURL,
                commentAuthor: comment.author,
                commentExcerpt: comment.excerpt
            )
        case let .newNotification(item):
            guard let url = item.commentWebURL ?? item.webURL else { return nil }
            return TimelineEvent(
                id: id,
                occurredAt: date,
                kind: .notification,
                sectionName: nil,
                title: item.title,
                repository: item.repository,
                number: nil,
                url: url,
                reason: item.reason,
                commentAuthor: item.commentAuthor,
                commentExcerpt: item.commentExcerpt
            )
        }
    }

    private static func make(
        id: UUID, at date: Date, kind: Kind,
        section: SectionConfig, channel: ChannelConfig?, pr: PullRequest
    ) -> TimelineEvent {
        TimelineEvent(
            id: id,
            occurredAt: date,
            kind: kind,
            sectionName: section.name,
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
        return events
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

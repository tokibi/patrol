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
    }

    public let id: UUID
    /// 検知時刻(記録側が付与する)
    public let occurredAt: Date
    public let kind: Kind
    public let sectionName: String
    public let sectionSymbolName: String
    public let title: String
    /// "owner/name" 形式
    public let repository: String
    public let number: Int
    public let url: URL

    public init(
        id: UUID,
        occurredAt: Date,
        kind: Kind,
        sectionName: String,
        sectionSymbolName: String,
        title: String,
        repository: String,
        number: Int,
        url: URL
    ) {
        self.id = id
        self.occurredAt = occurredAt
        self.kind = kind
        self.sectionName = sectionName
        self.sectionSymbolName = sectionSymbolName
        self.title = title
        self.repository = repository
        self.number = number
        self.url = url
    }

    /// 差分イベントからの変換。`.newNotification` は通知ペインと重複するためnil。
    public static func make(from event: Event, at date: Date, id: UUID = UUID()) -> TimelineEvent? {
        switch event {
        case let .newMatch(section, item):
            switch item {
            case let .pullRequest(pr):
                return make(id: id, at: date, kind: .newMatch, section: section, pr: pr)
            case let .issue(issue):
                return TimelineEvent(
                    id: id,
                    occurredAt: date,
                    kind: .newMatch,
                    sectionName: section.name,
                    sectionSymbolName: section.symbolName,
                    title: issue.title,
                    repository: issue.repository,
                    number: issue.number,
                    url: issue.url
                )
            }
        case let .ciFailed(section, pr):
            return make(id: id, at: date, kind: .ciFailed, section: section, pr: pr)
        case let .ciRecovered(section, pr):
            return make(id: id, at: date, kind: .ciRecovered, section: section, pr: pr)
        case let .reviewApproved(section, pr):
            return make(id: id, at: date, kind: .reviewApproved, section: section, pr: pr)
        case let .changesRequested(section, pr):
            return make(id: id, at: date, kind: .changesRequested, section: section, pr: pr)
        case .newNotification:
            return nil
        }
    }

    private static func make(
        id: UUID, at date: Date, kind: Kind, section: SectionConfig, pr: PullRequest
    ) -> TimelineEvent {
        TimelineEvent(
            id: id,
            occurredAt: date,
            kind: kind,
            sectionName: section.name,
            sectionSymbolName: section.symbolName,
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

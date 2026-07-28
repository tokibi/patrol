import Foundation

public struct NotificationContent: Equatable, Sendable {
    public let title: String
    public let body: String
    public let url: URL?

    public init(title: String, body: String, url: URL?) {
        self.title = title
        self.body = body
        self.url = url
    }
}

public enum Notifier {
    /// PR/issue系イベントを発生元フィルタの所属チャンネルへルーティングし、
    /// チャンネルのトグルでフィルタしてmacOS通知向けの内容に変換する。
    /// 一覧に無いチャンネルid(削除済み参照)のイベントは通知しない。
    /// 同一チャンネル×同一アイテム×同種イベントは最初の1件だけ残す(複数フィルタの重複マッチ対策)。
    /// 未読通知の新着はチャンネル外なので、通知を出すホストのid集合で制御する。
    public static func contents(
        for events: [Event],
        channels: [ChannelConfig],
        newNotificationEnabledHostIDs: Set<UUID>
    ) -> [NotificationContent] {
        let channelByID = Dictionary(channels.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        var emitted = Set<EmissionKey>()

        func channel(for section: SectionConfig) -> ChannelConfig? {
            channelByID[section.channelID]
        }
        func isFirstEmission(_ channel: ChannelConfig, _ kind: EmissionKey.Kind, _ itemID: String) -> Bool {
            emitted.insert(EmissionKey(channelID: channel.id, kind: kind, itemID: itemID)).inserted
        }
        /// PR系イベント共通の絞り込み: チャンネル解決 → トグル → 重複排除
        func prContent(
            _ section: SectionConfig, _ pr: PullRequest,
            kind: EmissionKey.Kind, isEnabled: (ChannelConfig) -> Bool, title: String
        ) -> NotificationContent? {
            guard let channel = channel(for: section), isEnabled(channel),
                  isFirstEmission(channel, kind, pr.id) else { return nil }
            return content(title: title, pr: pr)
        }

        return events.compactMap { event in
            switch event {
            case let .newMatch(section, item):
                guard let channel = channel(for: section), channel.notifyOnNewMatch,
                      isFirstEmission(channel, .newMatch, item.id) else { return nil }
                return NotificationContent(title: "\(channel.name)に追加", body: body(of: item), url: url(of: item))
            case let .ciFailed(section, pr):
                return prContent(section, pr, kind: .ciFailed, isEnabled: \.notifyOnCIChange, title: "CI失敗")
            case let .ciRecovered(section, pr):
                return prContent(section, pr, kind: .ciRecovered, isEnabled: \.notifyOnCIChange, title: "CI回復")
            case let .reviewApproved(section, pr):
                return prContent(section, pr, kind: .reviewApproved, isEnabled: \.notifyOnReviewDecision, title: "承認されました")
            case let .changesRequested(section, pr):
                return prContent(section, pr, kind: .changesRequested, isEnabled: \.notifyOnReviewDecision, title: "修正リクエスト")
            case let .newComment(section, item, comment):
                guard let channel = channel(for: section), channel.notifyOnNewComment,
                      isFirstEmission(channel, .newComment, item.id) else { return nil }
                return NotificationContent(
                    title: "新しいコメント",
                    body: "\(reference(of: item)) \(comment.author): \(comment.excerpt)",
                    url: comment.url ?? url(of: item)
                )
            case let .newNotification(item):
                guard newNotificationEnabledHostIDs.contains(item.hostID) else { return nil }
                return NotificationContent(
                    title: "新着通知",
                    body: "\(item.repository) \(item.title)",
                    url: item.webURL
                )
            }
        }
    }

    private struct EmissionKey: Hashable {
        enum Kind: Hashable {
            case newMatch, ciFailed, ciRecovered, reviewApproved, changesRequested, newComment
        }
        let channelID: UUID
        let kind: Kind
        let itemID: String
    }

    private static func content(title: String, pr: PullRequest) -> NotificationContent {
        NotificationContent(title: title, body: "\(pr.repository)#\(pr.number) \(pr.title)", url: pr.url)
    }

    private static func body(of item: WorkItem) -> String {
        switch item {
        case let .pullRequest(pr): "\(pr.repository)#\(pr.number) \(pr.title)"
        case let .issue(issue): "\(issue.repository)#\(issue.number) \(issue.title)"
        }
    }

    private static func url(of item: WorkItem) -> URL? {
        switch item {
        case let .pullRequest(pr): pr.url
        case let .issue(issue): issue.url
        }
    }

    /// "owner/name#番号" の短い参照(コメント通知の本文はタイトルではなく抜粋を主役にする)
    private static func reference(of item: WorkItem) -> String {
        switch item {
        case let .pullRequest(pr): "\(pr.repository)#\(pr.number)"
        case let .issue(issue): "\(issue.repository)#\(issue.number)"
        }
    }
}

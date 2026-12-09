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
    /// イベントを発生元クエリの所属チャンネルへルーティングし、
    /// チャンネルのトグルで選別してmacOS通知向けの内容に変換する。
    /// 一覧に存在しないチャンネルid(削除済み参照)のイベントは通知しない。
    /// 複数クエリの重複マッチに対処するため、同一チャンネル×同一アイテム×同種イベントは最初の1件のみ残す。
    public static func contents(
        for events: [Event],
        channels: [ChannelConfig]
    ) -> [NotificationContent] {
        let channelByID = Dictionary(channels.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        var emitted = Set<EmissionKey>()

        func channel(for query: QueryConfig) -> ChannelConfig? {
            channelByID[query.channelID]
        }
        func isFirstEmission(_ channel: ChannelConfig, _ kind: EmissionKey.Kind, _ itemID: String) -> Bool {
            emitted.insert(EmissionKey(channelID: channel.id, kind: kind, itemID: itemID)).inserted
        }
        /// PR系イベント共通の絞り込み: チャンネル解決 → トグル → 重複排除
        func prContent(
            _ query: QueryConfig, _ pr: PullRequest,
            kind: EmissionKey.Kind, isEnabled: (ChannelConfig) -> Bool, title: String
        ) -> NotificationContent? {
            guard let channel = channel(for: query), isEnabled(channel),
                  isFirstEmission(channel, kind, pr.id) else { return nil }
            return content(title: title, pr: pr)
        }

        return events.compactMap { event in
            switch event {
            case let .newMatch(query, item):
                guard let channel = channel(for: query), channel.notifyOnNewMatch,
                      isFirstEmission(channel, .newMatch, item.id) else { return nil }
                return NotificationContent(title: "\(channel.name)に追加", body: body(of: item), url: url(of: item))
            case let .ciFailed(query, pr):
                return prContent(query, pr, kind: .ciFailed, isEnabled: \.notifyOnCIChange, title: "チェック失敗")
            case let .ciRecovered(query, pr):
                return prContent(query, pr, kind: .ciRecovered, isEnabled: \.notifyOnCIChange, title: "チェック回復")
            case let .reviewApproved(query, pr):
                return prContent(query, pr, kind: .reviewApproved, isEnabled: \.notifyOnReviewDecision, title: "承認")
            case let .changesRequested(query, pr):
                return prContent(query, pr, kind: .changesRequested, isEnabled: \.notifyOnReviewDecision, title: "修正リクエスト")
            case let .newComment(query, item, comment):
                guard let channel = channel(for: query), channel.notifyOnNewComment,
                      isFirstEmission(channel, .newComment, item.id) else { return nil }
                return NotificationContent(
                    title: "新しいコメント",
                    body: "\(reference(of: item)) \(comment.author): \(comment.excerpt)",
                    url: comment.url ?? url(of: item)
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

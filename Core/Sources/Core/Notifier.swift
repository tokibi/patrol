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
    /// イベントに内包されたセクション設定のトグルでフィルタし、macOS通知向けの内容に変換する。
    /// 通知列(未読通知)の新着はセクション外なので、通知を出すホストのid集合で制御する。
    public static func contents(
        for events: [Event],
        newNotificationEnabledHostIDs: Set<UUID>
    ) -> [NotificationContent] {
        events.compactMap { event in
            switch event {
            case let .newMatch(section, item) where section.notifyOnNewMatch:
                return NotificationContent(title: "\(section.name)に追加", body: body(of: item), url: url(of: item))
            case let .ciFailed(section, pr) where section.notifyOnCIChange:
                return content(title: "CI失敗", pr: pr)
            case let .ciRecovered(section, pr) where section.notifyOnCIChange:
                return content(title: "CI回復", pr: pr)
            case let .reviewApproved(section, pr) where section.notifyOnReviewDecision:
                return content(title: "承認されました", pr: pr)
            case let .changesRequested(section, pr) where section.notifyOnReviewDecision:
                return content(title: "修正リクエスト", pr: pr)
            case let .newNotification(item) where newNotificationEnabledHostIDs.contains(item.hostID):
                return NotificationContent(
                    title: "新着通知",
                    body: "\(item.repository) \(item.title)",
                    url: item.webURL
                )
            default:
                return nil
            }
        }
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
}

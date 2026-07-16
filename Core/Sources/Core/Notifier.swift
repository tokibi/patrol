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

/// 通知のイベント種別ごとのON/OFF。デフォルト全てON。
public struct NotificationPrefs: Equatable, Sendable {
    public var reviewRequested: Bool
    /// ciFailed と ciRecovered の両方を制御
    public var ciFailure: Bool
    /// reviewApproved と changesRequested の両方を制御
    public var reviewDecision: Bool
    public var newNotification: Bool

    public init(
        reviewRequested: Bool = true,
        ciFailure: Bool = true,
        reviewDecision: Bool = true,
        newNotification: Bool = true
    ) {
        self.reviewRequested = reviewRequested
        self.ciFailure = ciFailure
        self.reviewDecision = reviewDecision
        self.newNotification = newNotification
    }
}

public enum Notifier {
    /// prefsでONのイベントだけをmacOS通知向けの内容に変換する。
    public static func contents(for events: [Event], prefs: NotificationPrefs) -> [NotificationContent] {
        events.compactMap { event in
            switch event {
            case let .newReviewRequest(pr) where prefs.reviewRequested:
                return content(title: "レビュー依頼", pr: pr)
            case let .ciFailed(pr) where prefs.ciFailure:
                return content(title: "CI失敗", pr: pr)
            case let .ciRecovered(pr) where prefs.ciFailure:
                return content(title: "CI回復", pr: pr)
            case let .reviewApproved(pr) where prefs.reviewDecision:
                return content(title: "承認されました", pr: pr)
            case let .changesRequested(pr) where prefs.reviewDecision:
                return content(title: "修正リクエスト", pr: pr)
            case let .newNotification(item) where prefs.newNotification:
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
        NotificationContent(
            title: title,
            body: "\(pr.repository)#\(pr.number) \(pr.title)",
            url: pr.url
        )
    }
}

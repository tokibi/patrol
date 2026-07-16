import Foundation

/// 通知対象になりうる差分イベント。
public enum Event: Equatable, Sendable {
    case newReviewRequest(PullRequest)
    case ciFailed(PullRequest)
    case ciRecovered(PullRequest)
    case reviewApproved(PullRequest)
    case changesRequested(PullRequest)
    case newNotification(NotificationItem)
}

public enum SnapshotDiff {
    /// 新旧スナップショットを比較してイベントを検出する。`old == nil`(初回)は空。
    /// 発火順: レビュー依頼 → myPRs(CI→レビューの順) → 通知。
    public static func events(old: Snapshot?, new: Snapshot) -> [Event] {
        guard let old else { return [] }
        var events: [Event] = []

        let knownReviewRequests = Set(old.reviewRequested.map(\.id))
        for pr in new.reviewRequested where !knownReviewRequests.contains(pr.id) {
            events.append(.newReviewRequest(pr))
        }

        let previousMyPRs = Dictionary(
            old.myPRs.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        for pr in new.myPRs {
            // oldに存在しない新規PRは対象外(newReviewRequestのみが新規を扱う)
            guard let previous = previousMyPRs[pr.id] else { continue }

            if !previous.isCIFailing && pr.isCIFailing {
                events.append(.ciFailed(pr))
            } else if previous.isCIFailing && pr.ciState == .success {
                events.append(.ciRecovered(pr))
            }

            if previous.reviewDecision != pr.reviewDecision {
                switch pr.reviewDecision {
                case .approved:
                    events.append(.reviewApproved(pr))
                case .changesRequested:
                    events.append(.changesRequested(pr))
                case .reviewRequired, .none:
                    break
                }
            }
        }

        let knownNotifications = Set(old.notifications.map(\.id))
        for notification in new.notifications where !knownNotifications.contains(notification.id) {
            events.append(.newNotification(notification))
        }

        return events
    }
}

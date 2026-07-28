import Foundation

/// 通知対象になりうる差分イベント。セクション定義を内包し、Notifierのフィルタを自明にする。
public enum Event: Equatable, Sendable {
    case newMatch(section: SectionConfig, item: WorkItem)
    case ciFailed(section: SectionConfig, pr: PullRequest)
    case ciRecovered(section: SectionConfig, pr: PullRequest)
    case reviewApproved(section: SectionConfig, pr: PullRequest)
    case changesRequested(section: SectionConfig, pr: PullRequest)
    case newComment(section: SectionConfig, item: WorkItem, comment: LatestComment)
    case newNotification(NotificationItem)
}

public enum SnapshotDiff {
    /// 新旧スナップショットを比較してイベントを検出する。
    /// - セクションはidで対応付ける。oldに存在しないセクション(新規/定義変更直後)はイベントを出さない
    /// - 初回(old == nil)は空
    /// - 発火順: セクション順(newMatch → CI → レビューの順) → 通知
    public static func events(old: Snapshot?, new: Snapshot, configs: [SectionConfig]) -> [Event] {
        guard let old else { return [] }
        var events: [Event] = []

        let previousSections = Dictionary(
            old.sections.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        let configByID = Dictionary(
            configs.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )

        for section in new.sections {
            guard let previous = previousSections[section.id],
                  let config = configByID[section.id] else { continue }

            let knownIDs = Set(previous.items.map(\.id))
            for item in section.items where !knownIDs.contains(item.id) {
                events.append(.newMatch(section: config, item: item))
            }

            let previousItems = Dictionary(
                previous.items.map { ($0.id, $0) },
                uniquingKeysWith: { first, _ in first }
            )
            for item in section.items {
                // 新規アイテムはnewMatchのみ(CI/レビュー/コメントイベントは既知アイテムの変化だけ)
                guard let prevItem = previousItems[item.id] else { continue }

                if let pr = item.pullRequest, let prev = prevItem.pullRequest {
                    if !prev.isCIFailing && pr.isCIFailing {
                        events.append(.ciFailed(section: config, pr: pr))
                    } else if prev.isCIFailing && pr.ciState == .success {
                        events.append(.ciRecovered(section: config, pr: pr))
                    }

                    if prev.reviewDecision != pr.reviewDecision {
                        switch pr.reviewDecision {
                        case .approved:
                            events.append(.reviewApproved(section: config, pr: pr))
                        case .changesRequested:
                            events.append(.changesRequested(section: config, pr: pr))
                        case .reviewRequired, .none:
                            break
                        }
                    }
                }

                if let comment = newComment(previous: prevItem, current: item) {
                    events.append(.newComment(section: config, item: item, comment: comment))
                }
            }
        }

        let knownNotifications = Set(old.notifications.map(\.id))
        for notification in new.notifications where !knownNotifications.contains(notification.id) {
            events.append(.newNotification(notification))
        }

        return events
    }

    /// 既知アイテムの新規コメント判定。会話コメントとレビュー提出(COMMENTED)の
    /// 2ストリームそれぞれで最新idの変化を見て、両方変化していれば新しい方を返す。
    /// 自分のコメント(isMine)と消滅(X→nil)は変化とみなさない。
    private static func newComment(previous: WorkItem, current: WorkItem) -> LatestComment? {
        func changed(_ prev: LatestComment?, _ new: LatestComment?) -> LatestComment? {
            guard let new, new.id != prev?.id, !new.isMine else { return nil }
            return new
        }

        let candidates: [LatestComment]
        switch (previous, current) {
        case let (.pullRequest(prev), .pullRequest(pr)):
            candidates = [
                changed(prev.latestComment, pr.latestComment),
                changed(prev.latestCommentedReview, pr.latestCommentedReview),
            ].compactMap(\.self)
        case let (.issue(prev), .issue(issue)):
            candidates = [changed(prev.latestComment, issue.latestComment)].compactMap(\.self)
        default:
            candidates = []
        }
        return candidates.max { $0.createdAt < $1.createdAt }
    }
}

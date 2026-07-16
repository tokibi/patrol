import Foundation

/// 通知対象になりうる差分イベント。セクション定義を内包し、Notifierのフィルタを自明にする。
public enum Event: Equatable, Sendable {
    case newMatch(section: SectionConfig, item: WorkItem)
    case ciFailed(section: SectionConfig, pr: PullRequest)
    case ciRecovered(section: SectionConfig, pr: PullRequest)
    case reviewApproved(section: SectionConfig, pr: PullRequest)
    case changesRequested(section: SectionConfig, pr: PullRequest)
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

            let previousPRs = Dictionary(
                previous.items.compactMap(\.pullRequest).map { ($0.id, $0) },
                uniquingKeysWith: { first, _ in first }
            )
            for item in section.items {
                // 新規アイテムはnewMatchのみ(CI/レビューイベントは既知のPRの変化だけ)
                guard let pr = item.pullRequest, let prev = previousPRs[pr.id] else { continue }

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
        }

        let knownNotifications = Set(old.notifications.map(\.id))
        for notification in new.notifications where !knownNotifications.contains(notification.id) {
            events.append(.newNotification(notification))
        }

        return events
    }
}

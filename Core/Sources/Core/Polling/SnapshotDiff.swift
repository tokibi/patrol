import Foundation

/// 通知対象になりうる差分イベント。クエリ定義を内包し、Notifierの選別を自明にする。
public enum Event: Equatable, Sendable {
    case newMatch(query: QueryConfig, item: WorkItem)
    case ciFailed(query: QueryConfig, pr: PullRequest)
    case ciRecovered(query: QueryConfig, pr: PullRequest)
    case reviewApproved(query: QueryConfig, pr: PullRequest)
    case changesRequested(query: QueryConfig, pr: PullRequest)
    case newComment(query: QueryConfig, item: WorkItem, comment: LatestComment)
}

public enum SnapshotDiff {
    /// 新旧スナップショットを比較してイベントを検出する。
    /// - クエリはidで対応付ける。oldに存在しないクエリ(新規/定義変更直後)はイベントを生成しない
    /// - 初回(old == nil)は空
    /// - 発火順: クエリ順(newMatch → アイテムごとにCI → レビュー → コメントの順)
    public static func events(old: Snapshot?, new: Snapshot, configs: [QueryConfig]) -> [Event] {
        guard let old else { return [] }
        var events: [Event] = []

        let previousQueries = Dictionary(
            old.queries.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )
        let configByID = Dictionary(
            configs.map { ($0.id, $0) },
            uniquingKeysWith: { first, _ in first }
        )

        for query in new.queries {
            guard let previous = previousQueries[query.id],
                  let config = configByID[query.id] else { continue }

            let knownIDs = Set(previous.items.map(\.id))
            for item in query.items where !knownIDs.contains(item.id) {
                events.append(.newMatch(query: config, item: item))
            }

            let previousItems = Dictionary(
                previous.items.map { ($0.id, $0) },
                uniquingKeysWith: { first, _ in first }
            )
            for item in query.items {
                // 新規アイテムはnewMatchのみ(CI/レビュー/コメントイベントは既知アイテムの変化に限る)
                guard let prevItem = previousItems[item.id] else { continue }

                if let pr = item.pullRequest, let prev = prevItem.pullRequest {
                    if !prev.isCIFailing && pr.isCIFailing {
                        events.append(.ciFailed(query: config, pr: pr))
                    } else if prev.isCIFailing && pr.ciState == .success {
                        events.append(.ciRecovered(query: config, pr: pr))
                    }

                    if prev.reviewDecision != pr.reviewDecision {
                        switch pr.reviewDecision {
                        case .approved:
                            events.append(.reviewApproved(query: config, pr: pr))
                        case .changesRequested:
                            events.append(.changesRequested(query: config, pr: pr))
                        case .reviewRequired, .none:
                            break
                        }
                    }
                }

                if let comment = newComment(previous: prevItem, current: item) {
                    events.append(.newComment(query: config, item: item, comment: comment))
                }
            }
        }

        return events
    }

    /// 既知アイテムの新規コメント判定。会話コメントとレビュー提出(COMMENTED)の
    /// 2ストリームそれぞれで最新idの変化を確認し、両方が変化している場合は新しい方を返す。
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

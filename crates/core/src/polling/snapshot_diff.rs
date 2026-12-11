//! 新旧スナップショットの差分からイベントを検出する(Swift版の `Polling/SnapshotDiff.swift`)。

use std::collections::HashSet;

use crate::collections::first_by_key;
use crate::models::{
    CiState, LatestComment, PullRequest, QuerySnapshot, ReviewDecision, Snapshot, WorkItem,
};
use crate::queries::QueryConfig;

/// 通知対象になりうる差分イベント。クエリ定義を内包し、Notifierの選別を自明にする。
/// PRは大きいため、`WorkItem` と同じく `Box` にして列挙体を小さく保つ
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    NewMatch {
        query: QueryConfig,
        item: WorkItem,
    },
    CiFailed {
        query: QueryConfig,
        pr: Box<PullRequest>,
    },
    CiRecovered {
        query: QueryConfig,
        pr: Box<PullRequest>,
    },
    ReviewApproved {
        query: QueryConfig,
        pr: Box<PullRequest>,
    },
    ChangesRequested {
        query: QueryConfig,
        pr: Box<PullRequest>,
    },
    NewComment {
        query: QueryConfig,
        item: WorkItem,
        comment: LatestComment,
    },
}

/// 新旧スナップショットを比較してイベントを検出する。
/// - クエリはidで対応付ける。oldに存在しないクエリ(新規/定義変更直後)はイベントを生成しない
/// - 初回(old == None)は空
/// - 発火順: クエリ順(newMatch → アイテムごとにCI → レビュー → コメントの順)
pub fn events(old: Option<&Snapshot>, new: &Snapshot, configs: &[QueryConfig]) -> Vec<Event> {
    let Some(old) = old else {
        return Vec::new();
    };
    let mut events = Vec::new();

    let previous_queries = first_by_key(&old.queries, |query: &QuerySnapshot| query.id);
    let config_by_id = first_by_key(configs, |config: &QueryConfig| config.id);

    for query in &new.queries {
        let (Some(previous), Some(config)) =
            (previous_queries.get(&query.id), config_by_id.get(&query.id))
        else {
            continue;
        };

        let known_ids: HashSet<&str> = previous.items.iter().map(WorkItem::id).collect();
        for item in &query.items {
            if !known_ids.contains(item.id()) {
                events.push(Event::NewMatch {
                    query: (*config).clone(),
                    item: item.clone(),
                });
            }
        }

        let previous_items = first_by_key(&previous.items, |item: &WorkItem| item.id().to_owned());
        for item in &query.items {
            // 新規アイテムはnewMatchのみ(CI/レビュー/コメントイベントは既知アイテムの変化に限る)
            let Some(previous_item) = previous_items.get(item.id()) else {
                continue;
            };

            if let (Some(pr), Some(prev)) = (item.pull_request(), previous_item.pull_request()) {
                push_pull_request_events(&mut events, config, prev, pr);
            }

            if let Some(comment) = new_comment(previous_item, item) {
                events.push(Event::NewComment {
                    query: (*config).clone(),
                    item: item.clone(),
                    comment,
                });
            }
        }
    }

    events
}

/// 既知PRのCI・レビュー判定の変化
fn push_pull_request_events(
    events: &mut Vec<Event>,
    config: &QueryConfig,
    prev: &PullRequest,
    pr: &PullRequest,
) {
    if !prev.is_ci_failing() && pr.is_ci_failing() {
        events.push(Event::CiFailed {
            query: config.clone(),
            pr: Box::new(pr.clone()),
        });
    } else if prev.is_ci_failing() && pr.ci_state == CiState::Success {
        events.push(Event::CiRecovered {
            query: config.clone(),
            pr: Box::new(pr.clone()),
        });
    }

    if prev.review_decision != pr.review_decision {
        match pr.review_decision {
            ReviewDecision::Approved => events.push(Event::ReviewApproved {
                query: config.clone(),
                pr: Box::new(pr.clone()),
            }),
            ReviewDecision::ChangesRequested => events.push(Event::ChangesRequested {
                query: config.clone(),
                pr: Box::new(pr.clone()),
            }),
            ReviewDecision::ReviewRequired | ReviewDecision::None => {}
        }
    }
}

/// Decides whether a known item has a new comment. It checks the latest id of each of the two streams,
/// conversation comments and review submissions (COMMENTED), and returns the newer one when both changed.
/// Its own comment (isMine) and a disappearance (X to None) do not count as a change.
/// If several comments arrive between ticks, only the latest one becomes an event. This is a deliberate choice of notification granularity, not an oversight.
fn new_comment(previous: &WorkItem, current: &WorkItem) -> Option<LatestComment> {
    fn changed(prev: Option<&LatestComment>, new: Option<&LatestComment>) -> Option<LatestComment> {
        let new = new?;
        if Some(new.id.as_str()) == prev.map(|prev| prev.id.as_str()) || new.is_mine {
            return None;
        }
        Some(new.clone())
    }

    let candidates: Vec<LatestComment> = match (previous, current) {
        (WorkItem::PullRequest(prev), WorkItem::PullRequest(pr)) => [
            changed(prev.latest_comment.as_ref(), pr.latest_comment.as_ref()),
            changed(
                prev.latest_commented_review.as_ref(),
                pr.latest_commented_review.as_ref(),
            ),
        ]
        .into_iter()
        .flatten()
        .collect(),
        (WorkItem::Issue(prev), WorkItem::Issue(issue)) => {
            changed(prev.latest_comment.as_ref(), issue.latest_comment.as_ref())
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    };
    // 同時刻なら先頭(会話コメント)を残す。Swiftの `max(by:)` が等しい要素で置き換えないのと同じ
    candidates.into_iter().reduce(|best, candidate| {
        if best.created_at < candidate.created_at {
            candidate
        } else {
            best
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::QueryId;
    use crate::test_data::{self, at};
    use crate::test_support as td;
    use proptest::prelude::*;

    struct Case {
        name: &'static str,
        old: Option<Snapshot>,
        new: Snapshot,
        expected: Vec<Event>,
    }

    fn sec() -> QueryConfig {
        test_data::query()
    }

    fn query(items: Vec<WorkItem>) -> QuerySnapshot {
        td::query_snapshot(test_data::FIRST_QUERY_ID, items)
    }

    fn snap(items: Vec<WorkItem>) -> Snapshot {
        td::snapshot(vec![query(items)])
    }

    fn item(pr: PullRequest) -> WorkItem {
        WorkItem::PullRequest(Box::new(pr))
    }

    fn pr_ci(id: &str, ci: CiState) -> PullRequest {
        td::pr_with(id, ci, ReviewDecision::None)
    }

    fn pr_review(id: &str, review: ReviewDecision) -> PullRequest {
        td::pr_with(id, CiState::None, review)
    }

    fn pr_comment(id: &str, comment: Option<LatestComment>) -> PullRequest {
        PullRequest {
            latest_comment: comment,
            ..td::pr(id)
        }
    }

    fn pr_reviewed(id: &str, review: Option<LatestComment>) -> PullRequest {
        PullRequest {
            latest_commented_review: review,
            ..td::pr(id)
        }
    }

    fn issue_comment(id: &str, comment: Option<LatestComment>) -> WorkItem {
        WorkItem::Issue(Box::new(crate::models::Issue {
            latest_comment: comment,
            ..td::issue(id)
        }))
    }

    fn boxed(pr: PullRequest) -> Box<PullRequest> {
        Box::new(pr)
    }

    #[test]
    fn event_detection_table() {
        let pr_a = td::pr_item("A");
        let issue_b = td::issue_item("B");
        let new_match = |item: &WorkItem| Event::NewMatch {
            query: sec(),
            item: item.clone(),
        };

        let cases = vec![
            Case {
                name: "初回(old nil)はイベントなし",
                old: None,
                new: snap(vec![pr_a.clone()]),
                expected: vec![],
            },
            Case {
                name: "新しいマッチ(PR)で発火",
                old: Some(snap(vec![])),
                new: snap(vec![pr_a.clone()]),
                expected: vec![new_match(&pr_a)],
            },
            Case {
                name: "新しいマッチ(issue)でも発火",
                old: Some(snap(vec![pr_a.clone()])),
                new: snap(vec![pr_a.clone(), issue_b.clone()]),
                expected: vec![new_match(&issue_b)],
            },
            Case {
                name: "既存アイテムでは発火しない",
                old: Some(snap(vec![pr_a.clone()])),
                new: snap(vec![pr_a.clone()]),
                expected: vec![],
            },
            Case {
                name: "oldに存在しないクエリはイベントなし(新規/定義変更直後の抑制)",
                old: Some(td::snapshot(vec![])),
                new: snap(vec![pr_a.clone()]),
                expected: vec![],
            },
            Case {
                name: "CI: success→failure で ciFailed",
                old: Some(snap(vec![item(pr_ci("M", CiState::Success))])),
                new: snap(vec![item(pr_ci("M", CiState::Failure))]),
                expected: vec![Event::CiFailed {
                    query: sec(),
                    pr: boxed(pr_ci("M", CiState::Failure)),
                }],
            },
            Case {
                name: "CI: pending→failure でも ciFailed",
                old: Some(snap(vec![item(pr_ci("M", CiState::Pending))])),
                new: snap(vec![item(pr_ci("M", CiState::Failure))]),
                expected: vec![Event::CiFailed {
                    query: sec(),
                    pr: boxed(pr_ci("M", CiState::Failure)),
                }],
            },
            Case {
                name: "CI: failure→success で ciRecovered",
                old: Some(snap(vec![item(pr_ci("M", CiState::Failure))])),
                new: snap(vec![item(pr_ci("M", CiState::Success))]),
                expected: vec![Event::CiRecovered {
                    query: sec(),
                    pr: boxed(pr_ci("M", CiState::Success)),
                }],
            },
            Case {
                name: "CI: pending→success は発火しない",
                old: Some(snap(vec![item(pr_ci("M", CiState::Pending))])),
                new: snap(vec![item(pr_ci("M", CiState::Success))]),
                expected: vec![],
            },
            Case {
                name: "レビュー: →approved / →changesRequested で発火、変化なしは発火しない",
                old: Some(snap(vec![
                    item(pr_review("M", ReviewDecision::ReviewRequired)),
                    item(pr_review("N", ReviewDecision::None)),
                    item(pr_review("O", ReviewDecision::Approved)),
                ])),
                new: snap(vec![
                    item(pr_review("M", ReviewDecision::Approved)),
                    item(pr_review("N", ReviewDecision::ChangesRequested)),
                    item(pr_review("O", ReviewDecision::Approved)),
                ]),
                expected: vec![
                    Event::ReviewApproved {
                        query: sec(),
                        pr: boxed(pr_review("M", ReviewDecision::Approved)),
                    },
                    Event::ChangesRequested {
                        query: sec(),
                        pr: boxed(pr_review("N", ReviewDecision::ChangesRequested)),
                    },
                ],
            },
            Case {
                name: "oldにない新規PRはCI/レビューイベントを発火しない(newMatchのみ)",
                old: Some(snap(vec![])),
                new: snap(vec![item(td::pr_with(
                    "M",
                    CiState::Failure,
                    ReviewDecision::Approved,
                ))]),
                expected: vec![new_match(&item(td::pr_with(
                    "M",
                    CiState::Failure,
                    ReviewDecision::Approved,
                )))],
            },
            Case {
                name: "コメント: 会話コメントのid変化(nil→C1含む)で発火",
                old: Some(snap(vec![td::pr_item("M")])),
                new: snap(vec![item(pr_comment("M", Some(td::comment("C1"))))]),
                expected: vec![Event::NewComment {
                    query: sec(),
                    item: item(pr_comment("M", Some(td::comment("C1")))),
                    comment: td::comment("C1"),
                }],
            },
            Case {
                name: "コメント: COMMENTEDレビューのid変化でも発火",
                old: Some(snap(vec![item(pr_reviewed("M", Some(td::comment("R1"))))])),
                new: snap(vec![item(pr_reviewed("M", Some(td::comment("R2"))))]),
                expected: vec![Event::NewComment {
                    query: sec(),
                    item: item(pr_reviewed("M", Some(td::comment("R2")))),
                    comment: td::comment("R2"),
                }],
            },
            Case {
                name: "コメント: 両ストリーム同時変化はcreatedAtの新しい方の1件だけ",
                old: Some(snap(vec![td::pr_item("M")])),
                new: snap(vec![item(both_streams())]),
                expected: vec![Event::NewComment {
                    query: sec(),
                    item: item(both_streams()),
                    comment: td::comment_at("R1", at(1_700_000_200)),
                }],
            },
            Case {
                name: "コメント: 自分のコメント(isMine)では発火しない",
                old: Some(snap(vec![td::pr_item("M")])),
                new: snap(vec![item(pr_comment(
                    "M",
                    Some(LatestComment {
                        is_mine: true,
                        ..td::comment("C1")
                    }),
                ))]),
                expected: vec![],
            },
            Case {
                name: "コメント: 新規アイテムはnewMatchのみ(コメント付きでも)",
                old: Some(snap(vec![])),
                new: snap(vec![item(pr_comment("M", Some(td::comment("C1"))))]),
                expected: vec![new_match(&item(pr_comment("M", Some(td::comment("C1")))))],
            },
            Case {
                name: "コメント: 変化なし・消えた(X→nil)は発火しない",
                old: Some(snap(vec![
                    item(pr_comment("M", Some(td::comment("C1")))),
                    item(pr_comment("N", Some(td::comment("C2")))),
                ])),
                new: snap(vec![
                    item(pr_comment("M", Some(td::comment("C1")))),
                    td::pr_item("N"),
                ]),
                expected: vec![],
            },
            Case {
                name: "コメント: issueの会話コメントでも発火",
                old: Some(snap(vec![td::issue_item("B")])),
                new: snap(vec![issue_comment("B", Some(dave("C3")))]),
                expected: vec![Event::NewComment {
                    query: sec(),
                    item: issue_comment("B", Some(dave("C3"))),
                    comment: dave("C3"),
                }],
            },
        ];

        for case in cases {
            assert_eq!(
                events(case.old.as_ref(), &case.new, &[sec()]),
                case.expected,
                "{}",
                case.name
            );
        }
    }

    fn dave(id: &str) -> LatestComment {
        LatestComment {
            author: "dave".to_owned(),
            ..td::comment(id)
        }
    }

    fn both_streams() -> PullRequest {
        PullRequest {
            latest_comment: Some(td::comment_at("C1", at(1_700_000_100))),
            latest_commented_review: Some(td::comment_at("R1", at(1_700_000_200))),
            ..td::pr("M")
        }
    }

    #[test]
    fn configs_missing_for_query_skips_it() {
        let orphan_id = QueryId::from_u128(0xFFFF);
        let orphan = td::query_snapshot(orphan_id, vec![td::pr_item("A")]);
        let produced = events(
            Some(&td::snapshot(vec![td::query_snapshot(orphan_id, vec![])])),
            &td::snapshot(vec![orphan]),
            &[sec()],
        );
        assert_eq!(produced, vec![], "configsに定義がないクエリは無視する");
    }

    /// Swiftの `max(by:)` は等しい要素で置き換えない。同時刻なら会話コメントが残る
    #[test]
    fn simultaneous_streams_keep_the_conversation_comment() {
        let same = at(1_700_000_100);
        let pr = PullRequest {
            latest_comment: Some(td::comment_at("C1", same)),
            latest_commented_review: Some(td::comment_at("R1", same)),
            ..td::pr("M")
        };
        let produced = events(
            Some(&snap(vec![td::pr_item("M")])),
            &snap(vec![item(pr)]),
            &[sec()],
        );
        assert_eq!(produced.len(), 1);
        assert!(matches!(
            &produced[0],
            Event::NewComment { comment, .. } if comment.id == "C1"
        ));
    }

    /// 同じidのアイテムが重複して返った場合、新規マッチはそのまま重複して発火する(Swift版のまま)
    #[test]
    fn duplicate_new_items_fire_twice() {
        let produced = events(
            Some(&snap(vec![])),
            &snap(vec![td::pr_item("A"), td::pr_item("A")]),
            &[sec()],
        );
        assert_eq!(produced.len(), 2);
    }

    fn arb_ci() -> impl Strategy<Value = CiState> {
        prop_oneof![
            Just(CiState::Success),
            Just(CiState::Failure),
            Just(CiState::Pending),
            Just(CiState::Error),
            Just(CiState::Expected),
            Just(CiState::None),
        ]
    }

    fn arb_review() -> impl Strategy<Value = ReviewDecision> {
        prop_oneof![
            Just(ReviewDecision::Approved),
            Just(ReviewDecision::ChangesRequested),
            Just(ReviewDecision::ReviewRequired),
            Just(ReviewDecision::None),
        ]
    }

    fn arb_item() -> impl Strategy<Value = WorkItem> {
        (
            "[A-D]",
            arb_ci(),
            arb_review(),
            proptest::option::of("[C-F]"),
            any::<bool>(),
        )
            .prop_map(|(id, ci, review, comment_id, is_pr)| {
                let comment = comment_id.map(|id| td::comment(&id));
                if is_pr {
                    item(PullRequest {
                        latest_comment: comment,
                        ..td::pr_with(&id, ci, review)
                    })
                } else {
                    issue_comment(&format!("I{id}"), comment)
                }
            })
    }

    fn arb_snapshot() -> impl Strategy<Value = Snapshot> {
        // 同じidのアイテムが重複すると、先頭を前回値として比較するためイベントが出うる。
        // 実際のスナップショットではidが一意なので、重複は除く
        proptest::collection::vec(arb_item(), 0..6).prop_map(|items| {
            let mut seen = HashSet::new();
            snap(
                items
                    .into_iter()
                    .filter(|item| seen.insert(item.id().to_owned()))
                    .collect(),
            )
        })
    }

    proptest! {
        /// 同じスナップショット同士の差分はイベントを生成しない(idが重複しても同じ)
        #[test]
        fn diff_of_a_snapshot_with_itself_is_empty(snapshot in arb_snapshot()) {
            prop_assert_eq!(events(Some(&snapshot), &snapshot, &[sec()]), vec![]);
        }

        /// 初回(old == None)は何があってもイベントなし
        #[test]
        fn first_snapshot_never_produces_events(snapshot in arb_snapshot()) {
            prop_assert_eq!(events(None, &snapshot, &[sec()]), vec![]);
        }

        /// 定義のないクエリはイベントを出さない
        #[test]
        fn queries_without_a_config_produce_no_events(old in arb_snapshot(), new in arb_snapshot()) {
            prop_assert_eq!(events(Some(&old), &new, &[]), vec![]);
        }

        /// 新規マッチは、oldに無いidのアイテム数と一致する(重複は個別に数える)
        #[test]
        fn new_match_count_equals_unknown_items(old in arb_snapshot(), new in arb_snapshot()) {
            let known: HashSet<&str> = old.queries[0].items.iter().map(WorkItem::id).collect();
            let expected = new.queries[0].items.iter().filter(|item| !known.contains(item.id())).count();
            let produced = events(Some(&old), &new, &[sec()])
                .into_iter()
                .filter(|event| matches!(event, Event::NewMatch { .. }))
                .count();
            prop_assert_eq!(produced, expected);
        }
    }
}

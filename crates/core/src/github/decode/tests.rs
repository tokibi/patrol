//! Details of reading and normalizing responses. Verifies, per `SearchResult`, the branches the Swift version's tests do not touch directly.

use serde_json::{json, Value};

use super::*;
use crate::test_data;

fn base_pr() -> Value {
    json!({
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z",
        "repository": {"nameWithOwner": "o/r"}
    })
}

fn base_issue() -> Value {
    json!({
        "__typename": "Issue",
        "id": "I_1", "title": "T", "url": "https://github.com/o/r/issues/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z",
        "repository": {"nameWithOwner": "o/r"}
    })
}

fn with(mut node: Value, extra: Value) -> Value {
    let Value::Object(extra) = extra else {
        panic!("objectを渡す");
    };
    node.as_object_mut().unwrap().extend(extra);
    node
}

fn items(nodes: Vec<Value>) -> Vec<WorkItem> {
    let result: SearchResult = serde_json::from_value(json!({ "nodes": nodes })).unwrap();
    result.work_items()
}

fn pr(extra: Value) -> PullRequest {
    let mut found = items(vec![with(base_pr(), extra)]);
    let WorkItem::PullRequest(pr) = found.remove(0) else {
        panic!("expected pull request");
    };
    *pr
}

fn issue(extra: Value) -> Issue {
    let mut found = items(vec![with(base_issue(), extra)]);
    let WorkItem::Issue(issue) = found.remove(0) else {
        panic!("expected issue");
    };
    *issue
}

fn rollup(state: &str, total_count: Option<i64>, nodes: Vec<Value>) -> Value {
    let mut contexts = json!({ "nodes": nodes });
    if let Some(total_count) = total_count {
        contexts["totalCount"] = json!(total_count);
    }
    json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {
        "state": state, "contexts": contexts
    }}}]}})
}

fn run(name: &str, conclusion: &str, started_at: Option<&str>, url: &str) -> Value {
    let mut node = json!({
        "__typename": "CheckRun", "name": name, "status": "COMPLETED",
        "conclusion": conclusion, "detailsUrl": url
    });
    if let Some(started_at) = started_at {
        node["startedAt"] = json!(started_at);
    }
    node
}

fn status(context: &str, state: &str, created_at: Option<&str>, url: &str) -> Value {
    let mut node = json!({
        "__typename": "StatusContext", "context": context, "state": state, "targetUrl": url
    });
    if let Some(created_at) = created_at {
        node["createdAt"] = json!(created_at);
    }
    node
}

fn check_urls(pr: &PullRequest) -> Vec<String> {
    pr.checks
        .iter()
        .map(|check| {
            check
                .url
                .as_ref()
                .map_or_else(String::new, ToString::to_string)
        })
        .collect()
}

fn check_names(pr: &PullRequest) -> Vec<&str> {
    pr.checks.iter().map(|check| check.name.as_str()).collect()
}

// MARK: - Node discrimination

#[test]
fn unsupported_and_incomplete_nodes_are_dropped() {
    let found = items(vec![
        json!({"__typename": "Discussion", "id": "D_1"}),
        json!({}),
        json!({"id": "PR_1"}),
        base_pr(),
        base_issue(),
    ]);

    let ids: Vec<_> = found.iter().map(WorkItem::id).collect();
    assert_eq!(ids, vec!["PR_1", "I_1"]);
}

#[test]
fn nodes_missing_a_required_field_are_dropped() {
    for key in ["id", "title", "url", "number", "updatedAt", "repository"] {
        for base in [base_pr(), base_issue()] {
            let mut node = base;
            node.as_object_mut().unwrap().remove(key);

            assert_eq!(items(vec![node]), Vec::new(), "{key}");
        }
    }
}

#[test]
fn null_nodes_give_no_items() {
    let missing: SearchResult = serde_json::from_value(json!({})).unwrap();
    let null: SearchResult = serde_json::from_value(json!({"nodes": null})).unwrap();

    assert_eq!(missing.work_items(), Vec::new());
    assert_eq!(null.work_items(), Vec::new());
}

#[test]
fn repository_without_name_fails_the_whole_result() {
    let result = serde_json::from_value::<SearchResult>(
        json!({"nodes": [with(base_pr(), json!({"repository": {}}))]}),
    );

    assert!(result.is_err());
}

#[test]
fn pull_request_fields_are_copied() {
    let pr = pr(json!({"isDraft": true, "reviewDecision": "CHANGES_REQUESTED"}));

    assert_eq!(pr.id, "PR_1");
    assert_eq!(pr.title, "T");
    assert_eq!(pr.url, test_data::url("https://github.com/o/r/pull/1"));
    assert_eq!(pr.repository, "o/r");
    assert_eq!(pr.number, 1);
    assert_eq!(pr.updated_at, test_data::at(1_782_907_200));
    assert!(pr.is_draft);
    assert_eq!(pr.review_decision, ReviewDecision::ChangesRequested);
    assert_eq!(pr.ci_state, CiState::None);
    assert_eq!(pr.latest_comment, None);
    assert_eq!(pr.latest_commented_review, None);
}

#[test]
fn pull_request_defaults() {
    let defaults = pr(json!({}));
    let unknown = pr(json!({"reviewDecision": "SOMETHING_NEW"}));

    assert!(!defaults.is_draft);
    assert_eq!(defaults.review_decision, ReviewDecision::None);
    assert_eq!(unknown.review_decision, ReviewDecision::None);
    for (raw, expected) in [
        ("APPROVED", ReviewDecision::Approved),
        ("REVIEW_REQUIRED", ReviewDecision::ReviewRequired),
    ] {
        assert_eq!(pr(json!({"reviewDecision": raw})).review_decision, expected);
    }
}

#[test]
fn issue_fields_are_copied() {
    let issue = issue(json!({
        "labels": {"nodes": [{"name": "bug", "color": "ff0000"}]},
        "comments": {"nodes": [{"id": "IC_1", "createdAt": "2026-07-02T10:00:00Z"}]}
    }));

    assert_eq!(issue.id, "I_1");
    assert_eq!(issue.title, "T");
    assert_eq!(issue.url, test_data::url("https://github.com/o/r/issues/1"));
    assert_eq!(issue.repository, "o/r");
    assert_eq!(issue.number, 1);
    assert_eq!(issue.updated_at, test_data::at(1_782_907_200));
    assert_eq!(issue.labels.len(), 1);
    assert_eq!(issue.latest_comment.unwrap().id, "IC_1");
}

// MARK: - Date and time

#[test]
fn dates_accept_offsets_and_reject_garbage() {
    let node = |updated_at: &str| with(base_pr(), json!({"updatedAt": updated_at}));
    let parse = |updated_at: &str| {
        serde_json::from_value::<SearchResult>(json!({"nodes": [node(updated_at)]}))
    };

    let shifted = parse("2026-07-01T21:00:00+09:00").unwrap().work_items();
    assert_eq!(
        shifted[0].pull_request().unwrap().updated_at,
        test_data::at(1_782_907_200)
    );
    assert!(parse("yesterday").is_err());
    assert!(parse("2026-07-01").is_err());
}

// MARK: - Check deduplication and order

#[test]
fn same_start_time_prefers_the_later_entry() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(2),
        vec![
            run(
                "test",
                "SUCCESS",
                Some("2026-07-01T12:00:00Z"),
                "https://x/first",
            ),
            run(
                "test",
                "SUCCESS",
                Some("2026-07-01T12:00:00Z"),
                "https://x/second",
            ),
        ],
    ));

    assert_eq!(check_urls(&pr), vec!["https://x/second"]);
}

#[test]
fn older_later_entry_does_not_replace_the_newer_one() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(2),
        vec![
            run(
                "test",
                "SUCCESS",
                Some("2026-07-01T12:00:00Z"),
                "https://x/newer",
            ),
            run(
                "test",
                "FAILURE",
                Some("2026-07-01T11:59:59Z"),
                "https://x/older",
            ),
        ],
    ));

    assert_eq!(check_urls(&pr), vec!["https://x/newer"]);
}

#[test]
fn entries_without_start_time_prefer_the_later_entry() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(2),
        vec![
            run("test", "SUCCESS", None, "https://x/first"),
            run("test", "SUCCESS", None, "https://x/second"),
        ],
    ));

    assert_eq!(check_urls(&pr), vec!["https://x/second"]);
}

#[test]
fn entry_with_start_time_beats_entry_without_regardless_of_order() {
    let dated = run(
        "test",
        "SUCCESS",
        Some("2026-07-01T12:00:00Z"),
        "https://x/dated",
    );
    let undated = run("test", "SUCCESS", None, "https://x/undated");

    let dated_first = pr(rollup(
        "SUCCESS",
        Some(2),
        vec![dated.clone(), undated.clone()],
    ));
    let dated_last = pr(rollup("SUCCESS", Some(2), vec![undated, dated]));

    assert_eq!(check_urls(&dated_first), vec!["https://x/dated"]);
    assert_eq!(check_urls(&dated_last), vec!["https://x/dated"]);
}

#[test]
fn commit_statuses_are_deduplicated_by_creation_time() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(3),
        vec![
            status(
                "ci/jenkins",
                "SUCCESS",
                Some("2026-07-01T12:00:00Z"),
                "https://x/new",
            ),
            status(
                "ci/jenkins",
                "FAILURE",
                Some("2026-07-01T11:00:00Z"),
                "https://x/old",
            ),
            status("ci/other", "PENDING", None, "https://x/other"),
        ],
    ));

    assert_eq!(check_names(&pr), vec!["ci/other", "ci/jenkins"]);
    assert_eq!(pr.checks[1].state, CheckState::Success);
    assert_eq!(pr.checks[1].url, Some(test_data::url("https://x/new")));
}

#[test]
fn checks_are_ordered_by_triage_rank_then_name() {
    let pr = pr(rollup(
        "FAILURE",
        Some(6),
        vec![
            run("skipped", "SKIPPED", None, "https://x/1"),
            run("b-ok", "SUCCESS", None, "https://x/2"),
            run("cancelled", "CANCELLED", None, "https://x/3"),
            run("b-fail", "TIMED_OUT", None, "https://x/4"),
            run("a-fail", "FAILURE", None, "https://x/5"),
            run("a-ok", "SUCCESS", None, "https://x/6"),
        ],
    ));

    assert_eq!(
        check_names(&pr),
        vec!["a-fail", "b-fail", "cancelled", "a-ok", "b-ok", "skipped"]
    );
}

/// Swift's `String <` is the order of scalar values normalized to NFC. The expected values match the result of `sorted()` in Swift 6
#[test]
fn checks_of_the_same_rank_are_ordered_like_swift_strings() {
    let names = [
        "f",
        "e\u{301}", // A decomposed é. Under NFC it becomes U+00E9, and sorts after f
        "e",
        "a",
        "B", // Uppercase comes before lowercase (not the locale's collation order)
        "\u{FF21}",
        "\u{10000}",
        "Z",
    ];
    let nodes = names
        .iter()
        .map(|name| run(name, "SUCCESS", None, "https://x/1"))
        .collect();
    let pr = pr(rollup("SUCCESS", Some(8), nodes));

    assert_eq!(
        check_names(&pr),
        vec!["B", "Z", "a", "e", "f", "e\u{301}", "\u{FF21}", "\u{10000}"]
    );
}

#[test]
fn composed_and_decomposed_names_are_ordered_the_same() {
    let order = |name: &str| {
        let nodes = vec![
            run("f", "SUCCESS", None, "https://x/1"),
            run(name, "SUCCESS", None, "https://x/2"),
        ];
        let pr = pr(rollup("SUCCESS", Some(2), nodes));
        pr.checks[0].name == "f"
    };

    assert!(order("\u{e9}"));
    assert!(order("e\u{301}"));
}

#[test]
fn names_that_are_canonically_equivalent_are_one_check() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(2),
        vec![
            run(
                "caf\u{e9}",
                "FAILURE",
                Some("2026-07-01T11:00:00Z"),
                "https://x/old",
            ),
            run(
                "cafe\u{301}",
                "SUCCESS",
                Some("2026-07-01T12:00:00Z"),
                "https://x/new",
            ),
        ],
    ));

    assert_eq!(check_names(&pr), vec!["cafe\u{301}"]);
    assert_eq!(pr.checks[0].state, CheckState::Success);
}

#[test]
fn check_name_combines_workflow_and_job() {
    let node = |workflow: Value| {
        let mut node = run("job", "SUCCESS", None, "https://x/1");
        node["checkSuite"] = json!({"workflowRun": {"workflow": workflow}});
        node
    };
    let name_of = |workflow: Value| {
        pr(rollup("SUCCESS", Some(1), vec![node(workflow)])).checks[0]
            .name
            .clone()
    };

    assert_eq!(name_of(json!({"name": "CI"})), "CI / job");
    assert_eq!(name_of(json!({"name": "job"})), "job");
    assert_eq!(name_of(json!({"name": null})), "job");
    assert_eq!(name_of(json!(null)), "job");
}

#[test]
fn nodes_that_cannot_be_read_as_checks_are_dropped() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(4),
        vec![
            run("ok", "SUCCESS", None, "https://x/1"),
            json!({"__typename": "StatusContext", "state": "SUCCESS"}),
            json!({"__typename": "CheckRun"}),
            json!({"__typename": "Unknown", "name": "x", "context": "x"}),
        ],
    ));

    assert_eq!(check_names(&pr), vec!["ok"]);
    assert_eq!(
        pr.checks_total_count, 4,
        "解釈できないcheckも件数には数える"
    );
}

#[test]
fn nodes_without_typename_are_not_checks() {
    let pr = pr(rollup(
        "SUCCESS",
        Some(1),
        vec![json!({"name": "x", "context": "y"})],
    ));

    assert_eq!(pr.checks, Vec::new());
}

// MARK: - ciState correction and counts

fn corrected_state(reported: &str, total_count: Option<i64>, nodes: Vec<Value>) -> CiState {
    pr(rollup(reported, total_count, nodes)).ci_state
}

#[test]
fn failing_rollup_is_corrected_from_the_breakdown() {
    let cancelled = run("a", "CANCELLED", None, "https://x/a");
    let success = run("b", "SUCCESS", None, "https://x/b");
    let pending = json!({"__typename": "CheckRun", "name": "c", "status": "QUEUED"});
    let skipped = run("d", "SKIPPED", None, "https://x/d");

    for reported in ["FAILURE", "ERROR"] {
        assert_eq!(
            corrected_state(reported, Some(2), vec![cancelled.clone(), success.clone()]),
            CiState::Success
        );
        assert_eq!(
            corrected_state(reported, Some(2), vec![cancelled.clone(), pending.clone()]),
            CiState::Pending
        );
        assert_eq!(
            corrected_state(
                reported,
                Some(3),
                vec![success.clone(), pending.clone(), skipped.clone()]
            ),
            CiState::Pending,
            "未完了があれば成功より優先する"
        );
    }
    assert_eq!(
        corrected_state("FAILURE", Some(2), vec![cancelled.clone(), skipped.clone()]),
        CiState::Failure,
        "成功も未完了もなければ集約値のまま"
    );
    assert_eq!(
        corrected_state("ERROR", Some(1), vec![skipped]),
        CiState::Error
    );
}

#[test]
fn failing_rollup_is_kept_when_a_check_failed() {
    let failure = run("a", "FAILURE", None, "https://x/a");
    let success = run("b", "SUCCESS", None, "https://x/b");

    assert_eq!(
        corrected_state("FAILURE", Some(2), vec![failure, success]),
        CiState::Failure
    );
}

#[test]
fn failing_rollup_is_kept_unless_every_context_was_read() {
    let success = run("b", "SUCCESS", None, "https://x/b");
    let unknown = json!({"__typename": "Unknown"});

    assert_eq!(
        corrected_state("FAILURE", Some(2), vec![success.clone()]),
        CiState::Failure,
        "取得上限で内訳が欠けている"
    );
    assert_eq!(
        corrected_state("FAILURE", Some(1), vec![success.clone(), success.clone()]),
        CiState::Failure,
        "totalCountが取得数と一致しない"
    );
    assert_eq!(
        corrected_state("FAILURE", None, vec![success.clone()]),
        CiState::Failure,
        "totalCountがない"
    );
    assert_eq!(
        corrected_state("FAILURE", Some(2), vec![success, unknown]),
        CiState::Failure,
        "解釈できないcontextがある"
    );
}

#[test]
fn only_failing_rollups_are_corrected() {
    let success = run("b", "SUCCESS", None, "https://x/b");
    let pending = json!({"__typename": "CheckRun", "name": "c", "status": "QUEUED"});

    for (reported, expected) in [
        ("PENDING", CiState::Pending),
        ("EXPECTED", CiState::Expected),
    ] {
        assert_eq!(
            corrected_state(reported, Some(1), vec![success.clone()]),
            expected
        );
    }
    assert_eq!(
        corrected_state("SUCCESS", Some(1), vec![pending]),
        CiState::Success
    );
}

#[test]
fn rollup_state_defaults_to_none() {
    assert_eq!(pr(json!({})).ci_state, CiState::None);
    assert_eq!(
        pr(json!({"commits": {"nodes": [{"commit": null}]}})).ci_state,
        CiState::None
    );
    assert_eq!(
        pr(json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "NEW_STATE"}}}]}}))
            .ci_state,
        CiState::None
    );
    assert_eq!(
        pr(json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {}}}}]}}))
            .ci_state,
        CiState::None
    );
}

#[test]
fn checks_total_count_adds_the_unfetched_checks() {
    let one = || run("a", "SUCCESS", None, "https://x/a");

    assert_eq!(
        pr(rollup("SUCCESS", Some(5), vec![one()])).checks_total_count,
        5
    );
    assert_eq!(
        pr(rollup("SUCCESS", None, vec![one()])).checks_total_count,
        1,
        "totalCountがなければ取得できた数"
    );
    assert_eq!(
        pr(rollup("SUCCESS", Some(0), vec![one()])).checks_total_count,
        1,
        "totalCountが少なくても、見えているcheckより減らさない"
    );
    assert_eq!(
        pr(rollup(
            "SUCCESS",
            Some(7),
            vec![
                one(),
                run("a", "SUCCESS", None, "https://x/again"),
                run("b", "SUCCESS", None, "https://x/b")
            ]
        ))
        .checks_total_count,
        6,
        "同名の履歴は表示から除くが、未取得の数には含めない"
    );
}

// MARK: - Reviewers and labels

#[test]
fn reviewers_follow_the_review_and_request_rules() {
    let pr = pr(json!({
        "reviewRequests": {"nodes": [
            {"requestedReviewer": {"name": "backend-team"}},
            {"requestedReviewer": {"login": "bob", "name": "ignored", "avatarUrl": "https://a.example.com/bob"}},
            {"requestedReviewer": null},
            {"requestedReviewer": {}},
            {}
        ]},
        "latestOpinionatedReviews": {"nodes": [
            {"state": "COMMENTED", "author": {"login": "carol"}},
            {"state": "CHANGES_REQUESTED", "author": {"login": "dave"}},
            {"state": "APPROVED", "author": {"login": "bob"}},
            {"state": "DISMISSED", "author": {"login": "erin"}},
            {"state": "APPROVED", "author": {"login": null}},
            {"state": "APPROVED", "author": null},
            {"state": null, "author": {"login": "frank"}}
        ]}
    }));

    let summary: Vec<_> = pr
        .reviewers
        .iter()
        .map(|reviewer| (reviewer.login.as_str(), reviewer.state))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("carol", ReviewerState::Commented),
            ("dave", ReviewerState::ChangesRequested),
            ("erin", ReviewerState::Commented),
            ("frank", ReviewerState::Commented),
            ("backend-team", ReviewerState::Requested),
            ("bob", ReviewerState::Requested),
        ]
    );
    assert_eq!(
        pr.reviewers[5].avatar_url,
        Some(test_data::url("https://a.example.com/bob"))
    );
    assert_eq!(pr.reviewers[0].avatar_url, None);
}

#[test]
fn approved_reviewer_state_is_kept_when_not_requested_again() {
    let pr = pr(json!({"latestOpinionatedReviews": {"nodes": [
        {"state": "APPROVED", "author": {"login": "alice", "avatarUrl": "https://a.example.com/alice"}}
    ]}}));

    assert_eq!(pr.reviewers.len(), 1);
    assert_eq!(pr.reviewers[0].state, ReviewerState::Approved);
    assert_eq!(
        pr.reviewers[0].avatar_url,
        Some(test_data::url("https://a.example.com/alice"))
    );
}

#[test]
fn labels_need_both_name_and_color() {
    let labels = pr(json!({"labels": {"nodes": [
        {"name": "ok", "color": "ffffff"},
        {"name": "no-color"},
        {"color": "000000"},
        {"name": "null-color", "color": null}
    ]}}))
    .labels;

    assert_eq!(
        labels,
        vec![LabelTag {
            name: "ok".to_owned(),
            color_hex: "ffffff".to_owned()
        }]
    );
    assert_eq!(pr(json!({"labels": null})).labels, Vec::new());
    assert_eq!(pr(json!({"labels": {"nodes": null}})).labels, Vec::new());
}

// MARK: - Latest comment

fn comment_node(extra: Value) -> Value {
    with(
        json!({"id": "IC_1", "createdAt": "2026-07-02T10:00:00Z"}),
        extra,
    )
}

fn latest_comment(comment: Value) -> Option<LatestComment> {
    pr(json!({"comments": {"nodes": [comment]}})).latest_comment
}

#[test]
fn conversation_comment_defaults() {
    let comment = latest_comment(comment_node(json!({}))).unwrap();

    assert_eq!(comment.id, "IC_1");
    assert_eq!(comment.author, "");
    assert_eq!(comment.excerpt, "");
    assert_eq!(comment.url, None);
    assert!(!comment.is_mine);
    assert_eq!(comment.created_at, test_data::at(1_782_986_400));
}

#[test]
fn conversation_comment_needs_id_and_creation_time() {
    assert_eq!(
        latest_comment(json!({"createdAt": "2026-07-02T10:00:00Z"})),
        None
    );
    assert_eq!(latest_comment(json!({"id": "IC_1"})), None);
}

#[test]
fn only_the_first_comment_node_is_used() {
    let comments = json!({"comments": {"nodes": [
        {"id": "IC_1", "createdAt": "2026-07-02T10:00:00Z"},
        {"id": "IC_2", "createdAt": "2026-07-02T11:00:00Z"}
    ]}});
    assert_eq!(pr(comments).latest_comment.unwrap().id, "IC_1");
    assert_eq!(pr(json!({"comments": {"nodes": []}})).latest_comment, None);
    assert_eq!(
        pr(json!({"comments": {"nodes": null}})).latest_comment,
        None
    );
    assert_eq!(pr(json!({"comments": null})).latest_comment, None);
}

#[test]
fn excerpt_is_trimmed_and_cut_at_200_characters() {
    let excerpt_of = |body: &str| {
        latest_comment(comment_node(json!({"bodyText": body})))
            .unwrap()
            .excerpt
    };

    assert_eq!(excerpt_of(" \n\t hello \u{3000}\n"), "hello");
    assert_eq!(excerpt_of("a".repeat(200).as_str()).len(), 200);
    assert_eq!(excerpt_of("a".repeat(201).as_str()), "a".repeat(200));
    assert_eq!(
        excerpt_of(&format!("  {}  ", "あ".repeat(250))),
        "あ".repeat(200),
        "空白を落としてから数える"
    );
    assert_eq!(excerpt_of("   "), "");
}

#[test]
fn excerpt_counts_grapheme_clusters_like_swift() {
    let family = "👨\u{200d}👩\u{200d}👧";
    let body = family.repeat(250);

    let cut = excerpt(Some(&body));

    assert_eq!(cut, family.repeat(200), "ZWJで結合した絵文字は1字");
    assert_eq!(excerpt(Some("e\u{301}e\u{301}")), "e\u{301}e\u{301}");
}

fn commented_review(extra: Value) -> Option<LatestComment> {
    let node = with(
        json!({"id": "PRR_1", "state": "COMMENTED", "createdAt": "2026-07-02T11:00:00Z",
               "url": "https://github.com/o/r/pull/1#pullrequestreview-1"}),
        extra,
    );
    pr(json!({"reviews": {"nodes": [node]}})).latest_commented_review
}

const REVIEW_URL: &str = "https://github.com/o/r/pull/1#pullrequestreview-1";
const THREAD_URL: &str = "https://github.com/o/r/pull/1#discussion_r1";

fn nested(extra: Value) -> Value {
    json!({"comments": {"nodes": [with(json!({"bodyText": "inline"}), extra)]}})
}

#[test]
fn commented_review_with_body_uses_the_review_itself() {
    let review = commented_review(with(
        json!({"bodyText": "  summary \n", "viewerDidAuthor": true, "author": {"login": "bob"}}),
        nested(json!({"url": THREAD_URL})),
    ))
    .unwrap();

    assert_eq!(review.id, "PRR_1");
    assert_eq!(review.author, "bob");
    assert_eq!(review.excerpt, "summary");
    assert_eq!(review.url, Some(test_data::url(REVIEW_URL)));
    assert!(review.is_mine);
    assert_eq!(review.created_at, test_data::at(1_782_990_000));
}

#[test]
fn commented_review_without_body_falls_back_to_the_nested_comment() {
    for body in [json!(null), json!(""), json!(" \n\t ")] {
        let review = commented_review(with(
            json!({"bodyText": body}),
            nested(json!({"url": THREAD_URL})),
        ))
        .unwrap();

        assert_eq!(review.excerpt, "inline");
        assert_eq!(review.url, Some(test_data::url(THREAD_URL)));
    }
}

#[test]
fn commented_review_keeps_the_review_url_when_the_nested_comment_has_none() {
    let review = commented_review(with(json!({"bodyText": ""}), nested(json!({})))).unwrap();

    assert_eq!(review.excerpt, "inline");
    assert_eq!(review.url, Some(test_data::url(REVIEW_URL)));
}

#[test]
fn commented_review_without_body_or_nested_comment_is_empty() {
    for extra in [
        json!({"bodyText": ""}),
        with(json!({"bodyText": ""}), json!({"comments": {"nodes": []}})),
        with(json!({"bodyText": ""}), json!({"comments": null})),
    ] {
        let review = commented_review(extra).unwrap();

        assert_eq!(review.excerpt, "");
        assert_eq!(review.author, "");
        assert!(!review.is_mine);
        assert_eq!(review.url, Some(test_data::url(REVIEW_URL)));
    }
}

#[test]
fn commented_review_needs_the_commented_state_id_and_creation_time() {
    let review = |node: Value| pr(json!({"reviews": {"nodes": [node]}})).latest_commented_review;

    assert_eq!(
        review(json!({"id": "PRR_1", "createdAt": "2026-07-02T11:00:00Z"})),
        None
    );
    assert_eq!(
        review(
            json!({"id": "PRR_1", "state": "CHANGES_REQUESTED", "createdAt": "2026-07-02T11:00:00Z"})
        ),
        None
    );
    assert_eq!(
        review(json!({"state": "COMMENTED", "createdAt": "2026-07-02T11:00:00Z"})),
        None
    );
    assert_eq!(review(json!({"id": "PRR_1", "state": "COMMENTED"})), None);
    assert_eq!(
        pr(json!({"reviews": {"nodes": []}})).latest_commented_review,
        None
    );
    assert_eq!(pr(json!({"reviews": null})).latest_commented_review, None);
}

#[test]
fn only_the_first_review_is_considered() {
    let reviews = json!({"reviews": {"nodes": [
        {"id": "PRR_1", "state": "APPROVED", "createdAt": "2026-07-02T11:00:00Z"},
        {"id": "PRR_2", "state": "COMMENTED", "createdAt": "2026-07-02T12:00:00Z"}
    ]}});

    assert_eq!(pr(reviews).latest_commented_review, None);
}

// MARK: - Envelope

#[test]
fn error_messages_collect_every_message() {
    let envelope: Envelope<Value> = serde_json::from_value(
        json!({"data": null, "errors": [{"message": "a"}, {"message": "b", "path": ["x"]}]}),
    )
    .unwrap();
    let without: Envelope<Value> = serde_json::from_value(json!({"data": null})).unwrap();

    assert_eq!(envelope.error_messages(), vec!["a", "b"]);
    assert_eq!(without.error_messages(), Vec::<String>::new());
    assert_eq!(envelope.errors.as_ref().unwrap()[0].path_head(), None);
    assert_eq!(envelope.errors.as_ref().unwrap()[1].path_head(), Some("x"));
}

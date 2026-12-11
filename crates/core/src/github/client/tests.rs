use std::sync::Arc;

use chrono::{DateTime, Utc};
use futures::executor::block_on;

use super::*;
use crate::github::transport::test_double::{response, StubTransport};
use crate::github::transport::TransportError;
use crate::hosts::{GitHubEndpoint, GitHubHost};
use crate::ids::QueryId;
use crate::models::{Check, CheckState, CiState, LabelTag, LatestComment, PullRequest, Reviewer};
use crate::models::{ReviewerState, WorkItem};
use crate::test_data;

struct StaticToken(Result<String, TokenError>);

#[async_trait]
impl TokenSource for StaticToken {
    async fn token(&self) -> Result<String, TokenError> {
        self.0.clone()
    }
}

fn client_with(transport: &Arc<StubTransport>, token: &str) -> GitHubClient {
    GitHubClient::new(
        GitHubEndpoint::dot_com(),
        transport.clone(),
        Arc::new(StaticToken(Ok(token.to_owned()))),
    )
}

fn stub(status: u16, body: &str) -> (Arc<StubTransport>, GitHubClient) {
    let transport = Arc::new(StubTransport::responding(status, body));
    let client = client_with(&transport, "test-token");
    (transport, client)
}

fn config(number: u128, search_query: &str) -> QueryConfig {
    QueryConfig {
        id: QueryId::from_u128(number),
        search_query: search_query.to_owned(),
        ..test_data::query()
    }
}

fn configs() -> Vec<QueryConfig> {
    vec![
        config(1, "is:open is:pr review-requested:@me label:need_review"),
        config(2, "is:open is:issue assignee:@me"),
    ]
}

fn fetch(body: &str) -> Vec<QueryFetchResult> {
    let (_, client) = stub(200, body);
    block_on(client.fetch_queries(&configs())).unwrap()
}

fn fetch_error(status: u16, headers: &[(&str, &str)]) -> GitHubClientError {
    let transport = Arc::new(StubTransport::new({
        let headers: Vec<(String, String)> = headers
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        move |_| {
            Ok(HttpResponse {
                status,
                headers: headers.clone(),
                body: Vec::new(),
            })
        }
    }));
    block_on(client_with(&transport, "t").fetch_queries(&[test_data::query()])).unwrap_err()
}

fn iso(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text)
        .unwrap()
        .with_timezone(&Utc)
}

fn pull_request(result: &QueryFetchResult) -> &PullRequest {
    result.items.as_ref().unwrap()[0].pull_request().unwrap()
}

fn sent_body(transport: &StubTransport) -> serde_json::Value {
    let requests = transport.requests();
    serde_json::from_slice(requests[0].body.as_ref().unwrap()).unwrap()
}

// MARK: - fetch_queries(FetchQueriesTests)

#[test]
fn decodes_multiple_queries_from_one_request() {
    let body = r#"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "Fix bug", "url": "https://github.com/o/r/pull/12",
        "number": 12, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "reviewDecision": null,
        "labels": {"nodes": [
          {"name": "need_review", "color": "d73a4a"},
          {"name": "backend", "color": "0e8a16"}
        ]},
        "reviewRequests": {"nodes": [
          {"requestedReviewer": {"login": "carol", "avatarUrl": "https://avatars.example.com/carol"}},
          {"requestedReviewer": {"login": "bob", "avatarUrl": "https://avatars.example.com/bob"}}
        ]},
        "latestOpinionatedReviews": {"nodes": [
          {"state": "APPROVED", "author": {"login": "alice", "avatarUrl": "https://avatars.example.com/alice"}},
          {"state": "CHANGES_REQUESTED", "author": {"login": "bob", "avatarUrl": "https://avatars.example.com/bob"}}
        ]},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}
      }]},
      "q1": {"nodes": [{
        "__typename": "Issue",
        "id": "I_1", "title": "Broken", "url": "https://github.com/o/r/issues/34",
        "number": 34, "updatedAt": "2026-07-03T12:00:00Z",
        "labels": {"nodes": [{"name": "bug", "color": "d73a4a"}]},
        "repository": {"nameWithOwner": "o/r"}
      }]}
    }}
    "#;
    let (transport, client) = stub(200, body);

    let results = block_on(client.fetch_queries(&configs())).unwrap();

    assert_eq!(results.len(), 2);
    let items = results[0].items.as_ref().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id(), "PR_1");
    let pr = pull_request(&results[0]);
    assert_eq!(pr.ci_state, CiState::Success);
    let avatar = |name: &str| {
        Some(test_data::url(&format!(
            "https://avatars.example.com/{name}"
        )))
    };
    assert_eq!(
        pr.reviewers,
        vec![
            // Reviewed (not re-requested) reviewers come first, and waiting ones after. A re-request (bob) counts as waiting
            Reviewer {
                login: "alice".to_owned(),
                avatar_url: avatar("alice"),
                state: ReviewerState::Approved
            },
            Reviewer {
                login: "carol".to_owned(),
                avatar_url: avatar("carol"),
                state: ReviewerState::Requested
            },
            Reviewer {
                login: "bob".to_owned(),
                avatar_url: avatar("bob"),
                state: ReviewerState::Requested
            },
        ]
    );
    assert_eq!(
        pr.labels,
        vec![
            LabelTag {
                name: "need_review".to_owned(),
                color_hex: "d73a4a".to_owned()
            },
            LabelTag {
                name: "backend".to_owned(),
                color_hex: "0e8a16".to_owned()
            },
        ]
    );
    let issues = results[1].items.as_ref().unwrap();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].id(), "I_1");
    assert!(issues[0].pull_request().is_none());
    let WorkItem::Issue(issue) = &issues[0] else {
        panic!("expected issue");
    };
    assert_eq!(
        issue.labels,
        vec![LabelTag {
            name: "bug".to_owned(),
            color_hex: "d73a4a".to_owned()
        }]
    );

    assert_eq!(
        transport.requests().len(),
        1,
        "全クエリを1リクエストに束ねる"
    );
    let sent = sent_body(&transport);
    let variables = &sent["variables"];
    assert_eq!(
        variables["q0"],
        "is:open is:pr review-requested:@me label:need_review"
    );
    assert_eq!(variables["q1"], "is:open is:issue assignee:@me");
    let query = sent["query"].as_str().unwrap();
    assert!(query.contains("$q0: String!"));
    assert!(query.contains("q1: search(query: $q1"));
}

#[test]
fn decodes_latest_comment_streams() {
    let body = r##"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_9", "title": "T", "url": "https://github.com/o/r/pull/9",
        "number": 9, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "comments": {"nodes": [{
          "id": "IC_1", "author": {"login": "alice"}, "bodyText": "  nice work  ",
          "url": "https://github.com/o/r/pull/9#issuecomment-1",
          "viewerDidAuthor": false, "createdAt": "2026-07-02T10:00:00Z"
        }]},
        "reviews": {"nodes": [{
          "id": "PRR_1", "state": "COMMENTED", "bodyText": "",
          "url": "https://github.com/o/r/pull/9#pullrequestreview-1",
          "viewerDidAuthor": false, "createdAt": "2026-07-02T11:00:00Z",
          "author": {"login": "bob"},
          "comments": {"nodes": [{
            "bodyText": "inline reply",
            "url": "https://github.com/o/r/pull/9#discussion_r1",
            "author": {"login": "bob"}
          }]}
        }]}
      }]},
      "q1": {"nodes": [{
        "__typename": "Issue",
        "id": "I_1", "title": "B", "url": "https://github.com/o/r/issues/34",
        "number": 34, "updatedAt": "2026-07-03T12:00:00Z",
        "repository": {"nameWithOwner": "o/r"},
        "comments": {"nodes": [{
          "id": "IC_2", "author": {"login": "dave"}, "bodyText": "me too",
          "url": "https://github.com/o/r/issues/34#issuecomment-2",
          "viewerDidAuthor": true, "createdAt": "2026-07-03T13:00:00Z"
        }]}
      }]}
    }}
    "##;
    let (transport, client) = stub(200, body);

    let results = block_on(client.fetch_queries(&configs())).unwrap();

    let pr = pull_request(&results[0]);
    assert_eq!(
        pr.latest_comment,
        Some(LatestComment {
            id: "IC_1".to_owned(),
            author: "alice".to_owned(),
            excerpt: "nice work".to_owned(),
            url: Some(test_data::url(
                "https://github.com/o/r/pull/9#issuecomment-1"
            )),
            is_mine: false,
            created_at: iso("2026-07-02T10:00:00Z"),
        }),
        "会話コメント。抜粋は前後の空白を落とす"
    );
    assert_eq!(
        pr.latest_commented_review,
        Some(LatestComment {
            id: "PRR_1".to_owned(),
            author: "bob".to_owned(),
            excerpt: "inline reply".to_owned(),
            url: Some(test_data::url(
                "https://github.com/o/r/pull/9#discussion_r1"
            )),
            is_mine: false,
            created_at: iso("2026-07-02T11:00:00Z"),
        }),
        "本文が空の暗黙レビューは内包コメントから抜粋・URLを取る"
    );

    let WorkItem::Issue(issue) = &results[1].items.as_ref().unwrap()[0] else {
        panic!("expected issue");
    };
    assert_eq!(issue.latest_comment.as_ref().unwrap().id, "IC_2");
    assert!(
        issue.latest_comment.as_ref().unwrap().is_mine,
        "viewerDidAuthorがそのまま乗る"
    );

    let query = sent_body(&transport)["query"].as_str().unwrap().to_owned();
    assert!(query.contains("comments(last: 1)"));
    assert!(query.contains("reviews(last: 1)"));
}

#[test]
fn review_stream_rules() {
    let long_body = "a".repeat(250);
    let body = r##"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "reviews": {"nodes": [{
          "id": "PRR_2", "state": "APPROVED", "bodyText": "lgtm",
          "url": "https://github.com/o/r/pull/1#pullrequestreview-2",
          "viewerDidAuthor": false, "createdAt": "2026-07-02T10:00:00Z",
          "author": {"login": "alice"}
        }]}
      }]},
      "q1": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_2", "title": "U", "url": "https://github.com/o/r/pull/2",
        "number": 2, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "reviews": {"nodes": [{
          "id": "PRR_3", "state": "COMMENTED", "bodyText": "LONG_BODY",
          "url": "https://github.com/o/r/pull/2#pullrequestreview-3",
          "viewerDidAuthor": false, "createdAt": "2026-07-02T10:00:00Z",
          "author": {"login": "bob"}
        }]}
      }]}
    }}
    "##
    .replace("LONG_BODY", &long_body);

    let results = fetch(&body);

    let approved_only = pull_request(&results[0]);
    assert_eq!(
        approved_only.latest_commented_review, None,
        "COMMENTED以外のレビューはコメント扱いしない"
    );
    assert_eq!(
        approved_only.latest_comment, None,
        "commentsキーが無くても他フィールドは通常通りデコードされる"
    );
    assert_eq!(approved_only.id, "PR_1");

    let commented = pull_request(&results[1])
        .latest_commented_review
        .as_ref()
        .unwrap();
    assert_eq!(
        commented.url,
        Some(test_data::url(
            "https://github.com/o/r/pull/2#pullrequestreview-3"
        )),
        "本文があるレビューはレビュー自身のURLを使う"
    );
    assert_eq!(
        commented.excerpt.chars().count(),
        200,
        "抜粋は200字に切り詰める"
    );
}

fn check(name: &str, state: CheckState, url: &str) -> Check {
    Check {
        name: name.to_owned(),
        state,
        url: Some(test_data::url(url)),
    }
}

#[test]
fn decodes_check_contexts_into_checks() {
    // Regardless of API order, display is in action-needed order. Within the same state, sorted by display name
    let body = r#"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {
          "state": "FAILURE",
          "contexts": {
            "totalCount": 6,
            "nodes": [
              {"__typename": "CheckRun", "name": "vrt", "status": "COMPLETED",
               "conclusion": "SUCCESS", "detailsUrl": "https://github.com/o/r/runs/3",
               "checkSuite": {"workflowRun": {"workflow": {"name": "vrt"}}}},
              {"__typename": "StatusContext", "context": "ci/jenkins",
               "state": "SUCCESS", "targetUrl": "https://jenkins.example.com/job/9"},
              {"__typename": "CheckRun", "name": "build", "status": "COMPLETED",
               "conclusion": "FAILURE", "detailsUrl": "https://github.com/o/r/runs/1",
               "checkSuite": {"workflowRun": {"workflow": {"name": "CI"}}}},
              {"__typename": "CheckRun", "name": "lint", "status": "IN_PROGRESS",
               "conclusion": null, "detailsUrl": "https://github.com/o/r/runs/2",
               "checkSuite": {"workflowRun": null}},
              {"__typename": "CheckRun", "name": null}
            ]
          }
        }}}]}
      }]},
      "q1": {"nodes": []}
    }}
    "#;

    let results = fetch(body);

    let pr = pull_request(&results[0]);
    assert_eq!(pr.ci_state, CiState::Failure, "集約値は従来通り取れる");
    assert_eq!(
        pr.checks,
        vec![
            check(
                "CI / build",
                CheckState::Failure,
                "https://github.com/o/r/runs/1"
            ),
            check("lint", CheckState::Pending, "https://github.com/o/r/runs/2"),
            check(
                "ci/jenkins",
                CheckState::Success,
                "https://jenkins.example.com/job/9"
            ),
            check("vrt", CheckState::Success, "https://github.com/o/r/runs/3"),
        ],
        "失敗→実行中→成功の要行動順、同順位は表示名順(ci/jenkinsがvrtより先)。\
         ワークフロー名があれば「ワークフロー / ジョブ」、同名なら畳む。name欠落ノードは除外"
    );
    assert_eq!(
        pr.checks_total_count, 6,
        "取得上限で切れているかをtotalCountで判定できる"
    );
}

#[test]
fn successful_checks_override_failing_rollup_only_when_all_contexts_are_fetched() {
    // GitHub can keep both the pre-rerun CANCELLED and the post-rerun SUCCESS in contexts, while
    // making statusCheckRollup.state FAILURE (sakurainc/eureco#2216).
    let body = r#"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {
          "state": "FAILURE",
          "contexts": {
            "totalCount": 3,
            "nodes": [
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "CANCELLED"},
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "SUCCESS"},
              {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED",
               "conclusion": "SKIPPED"}
            ]
          }
        }}}]}
      }]},
      "q1": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_2", "title": "U", "url": "https://github.com/o/r/pull/2",
        "number": 2, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {
          "state": "FAILURE",
          "contexts": {
            "totalCount": 4,
            "nodes": [
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "CANCELLED"},
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "SUCCESS"},
              {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED",
               "conclusion": "SKIPPED"}
            ]
          }
        }}}]}
      }]}
    }}
    "#;

    let results = fetch(body);

    let pr = pull_request(&results[0]);
    assert_eq!(
        pr.ci_state,
        CiState::Success,
        "明示的な失敗がない完了済みcheckを失敗表示しない"
    );
    let states: Vec<_> = pr.checks.iter().map(|check| check.state).collect();
    assert_eq!(
        states,
        vec![CheckState::Success, CheckState::Skipped],
        "再実行前のキャンセル済みrunは同じcheckの履歴として隠す"
    );
    assert_eq!(
        pr.checks_total_count, 2,
        "隠した履歴を未取得checkとして数えない"
    );
    assert_eq!(
        pull_request(&results[1]).ci_state,
        CiState::Failure,
        "未取得のcheckがあればGitHubの集約値を維持する"
    );
}

#[test]
fn keeps_only_latest_check_run_for_same_workflow_and_job() {
    // statusCheckRollup.contexts can also return past runs of the same workflow/job
    // (sakurainc/eureco#2237). Picks the latest by startedAt, not by API order.
    let body = r#"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {
          "state": "SUCCESS",
          "contexts": {
            "totalCount": 3,
            "nodes": [
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "SUCCESS", "startedAt": "2026-07-01T12:00:00Z",
               "detailsUrl": "https://github.com/o/r/runs/latest",
               "checkSuite": {"workflowRun": {"workflow": {"name": "CI"}}}},
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "SUCCESS", "startedAt": "2026-07-01T11:00:00Z",
               "detailsUrl": "https://github.com/o/r/runs/vrt",
               "checkSuite": {"workflowRun": {"workflow": {"name": "VRT"}}}},
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "FAILURE", "startedAt": "2026-07-01T10:00:00Z",
               "detailsUrl": "https://github.com/o/r/runs/old",
               "checkSuite": {"workflowRun": {"workflow": {"name": "CI"}}}}
            ]
          }
        }}}]}
      }]},
      "q1": {"nodes": []}
    }}
    "#;

    let results = fetch(body);

    let pr = pull_request(&results[0]);
    assert_eq!(
        pr.checks,
        vec![
            check(
                "CI / test",
                CheckState::Success,
                "https://github.com/o/r/runs/latest"
            ),
            check(
                "VRT / test",
                CheckState::Success,
                "https://github.com/o/r/runs/vrt"
            ),
        ],
        "同じworkflow/jobは最新runだけにし、別workflowの同名jobは残す"
    );
    assert_eq!(
        pr.checks_total_count, 2,
        "履歴の重複を未取得checkとして数えない"
    );
}

#[test]
fn pending_check_does_not_become_successful_when_correcting_failing_rollup() {
    let body = r#"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {
          "state": "FAILURE",
          "contexts": {
            "totalCount": 3,
            "nodes": [
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "CANCELLED"},
              {"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
               "conclusion": "SUCCESS"},
              {"__typename": "CheckRun", "name": "lint", "status": "IN_PROGRESS",
               "conclusion": null}
            ]
          }
        }}}]}
      }]},
      "q1": {"nodes": []}
    }}
    "#;

    let results = fetch(body);

    assert_eq!(
        pull_request(&results[0]).ci_state,
        CiState::Pending,
        "明示的な失敗がなくても未完了checkがあれば成功扱いしない"
    );
}

#[test]
fn checks_are_empty_when_rollup_has_no_contexts() {
    // Does not break for the old response shape (no contexts) or a PR with no check configured
    let body = r#"
    {"data": {
      "q0": {"nodes": [{
        "__typename": "PullRequest",
        "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
        "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
        "repository": {"nameWithOwner": "o/r"},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}
      }]},
      "q1": {"nodes": []}
    }}
    "#;

    let results = fetch(body);

    let pr = pull_request(&results[0]);
    assert_eq!(pr.ci_state, CiState::Success);
    assert_eq!(pr.checks, Vec::<Check>::new());
    assert_eq!(pr.checks_total_count, 0);
}

#[test]
fn maps_partial_error_to_the_failed_query() {
    let body = r#"
    {"data": {
      "q0": {"nodes": []},
      "q1": null
    },
    "errors": [{"message": "invalid query", "path": ["q1"]}]}
    "#;

    let results = fetch(body);

    assert!(results[0].items.is_some());
    assert_eq!(results[0].error_message, None);
    assert_eq!(results[1].items, None);
    assert_eq!(results[1].error_message.as_deref(), Some("invalid query"));
}

#[test]
fn empty_configs_return_empty_without_request() {
    let (transport, client) = stub(200, "{}");

    let results = block_on(client.fetch_queries(&[])).unwrap();

    assert!(results.is_empty());
    assert!(transport.requests().is_empty());
}

// MARK: - GitHubClientTests

#[test]
fn viewer_login_decodes_login_and_sends_bearer_token() {
    let (transport, _) = stub(200, r#"{"data": {"viewer": {"login": "tokibi"}}}"#);
    let client = client_with(&transport, "gho_secret");

    let login = block_on(client.viewer_login()).unwrap();

    assert_eq!(login, "tokibi");
    assert_eq!(
        transport.requests()[0].header("Authorization"),
        Some("Bearer gho_secret")
    );
}

#[test]
fn fetch_queries_throws_graph_ql_error_when_data_is_null() {
    let (_, client) = stub(200, r#"{"data": null, "errors": [{"message": "boom"}]}"#);

    let error = block_on(client.fetch_queries(&[test_data::query()])).unwrap_err();

    assert_eq!(error, GitHubClientError::GraphQl(vec!["boom".to_owned()]));
}

#[test]
fn unauthorized_on401() {
    assert_eq!(fetch_error(401, &[]), GitHubClientError::Unauthorized);
}

#[test]
fn rate_limited_on403_with_reset_header() {
    let error = fetch_error(403, &[("X-RateLimit-Reset", "1780000000")]);

    assert_eq!(
        error,
        GitHubClientError::RateLimited {
            reset_at: Some(test_data::at(1_780_000_000))
        }
    );
}

// MARK: - Tests added in the Rust version (request shape, status decisions, error mapping)

#[test]
fn viewer_request_posts_only_the_query_to_the_graphql_url() {
    let transport = Arc::new(StubTransport::responding(
        200,
        r#"{"data": {"viewer": {"login": "tokibi"}}}"#,
    ));
    let ghes = GitHubHost::new(test_data::unique_host_id(), "ghes.example.com");
    let client = GitHubClient::new(
        ghes.endpoint(),
        transport.clone(),
        Arc::new(StaticToken(Ok("tok".to_owned()))),
    );

    block_on(client.viewer_login()).unwrap();

    let requests = transport.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, HttpMethod::Post);
    assert_eq!(
        requests[0].url.as_str(),
        "https://ghes.example.com/api/graphql"
    );
    assert_eq!(
        requests[0].headers,
        vec![
            ("Authorization".to_owned(), "Bearer tok".to_owned()),
            ("Content-Type".to_owned(), "application/json".to_owned()),
        ]
    );
    assert_eq!(
        String::from_utf8(requests[0].body.clone().unwrap()).unwrap(),
        r#"{"query":"query { viewer { login } }"}"#,
        "変数がなければvariablesキーごと省略する"
    );
}

#[test]
fn fetch_queries_body_lists_variables_in_alias_order() {
    let (transport, client) = stub(200, r#"{"data": {"q0": null, "q1": null}}"#);

    block_on(client.fetch_queries(&configs())).unwrap();

    let body = String::from_utf8(transport.requests()[0].body.clone().unwrap()).unwrap();
    assert!(body.starts_with(r#"{"query":"query($q0: String!, $q1: String!) {"#));
    assert!(
        body.ends_with(
            r#","variables":{"q0":"is:open is:pr review-requested:@me label:need_review","q1":"is:open is:issue assignee:@me"}}"#
        ),
        "{body}"
    );
}

#[test]
fn search_document_matches_the_swift_document() {
    assert_eq!(search_document(2), SWIFT_DOCUMENT_FOR_TWO_QUERIES);
}

#[test]
fn search_document_defines_one_alias_per_query() {
    let document = search_document(3);

    assert!(document.starts_with("query($q0: String!, $q1: String!, $q2: String!) {\n"));
    assert!(document.contains(
        "\n  q2: search(query: $q2, type: ISSUE, first: 30) { nodes { __typename ...prFields ...issueFields } }\n}\nfragment commentFields"
    ));
    assert!(!document.contains("q3"));
    assert!(search_document(1).starts_with("query($q0: String!) {\n  q0: search("));
}

#[test]
fn token_failure_is_reported_without_sending_a_request() {
    let transport = Arc::new(StubTransport::responding(200, "{}"));
    let client = GitHubClient::new(
        GitHubEndpoint::dot_com(),
        transport.clone(),
        Arc::new(StaticToken(Err(TokenError::GhNotInstalled))),
    );

    let viewer = block_on(client.viewer_login()).unwrap_err();
    let queries = block_on(client.fetch_queries(&[test_data::query()])).unwrap_err();

    assert_eq!(viewer, GitHubClientError::Token(TokenError::GhNotInstalled));
    assert_eq!(
        queries,
        GitHubClientError::Token(TokenError::GhNotInstalled)
    );
    assert!(transport.requests().is_empty());
}

#[test]
fn transport_failure_is_reported_as_transport_error() {
    let transport = Arc::new(StubTransport::new(|_| {
        Err(TransportError("offline".to_owned()))
    }));
    let client = client_with(&transport, "t");

    assert_eq!(
        block_on(client.viewer_login()),
        Err(GitHubClientError::Transport("offline".to_owned()))
    );
    assert_eq!(
        block_on(client.fetch_queries(&[test_data::query()])),
        Err(GitHubClientError::Transport("offline".to_owned()))
    );
}

#[test]
fn undecodable_response_is_reported_as_transport_error() {
    for body in ["", "not json", r#"{"data": {"viewer": null}}"#] {
        let (_, client) = stub(200, body);

        assert!(
            matches!(
                block_on(client.viewer_login()),
                Err(GitHubClientError::Transport(_))
            ),
            "{body}"
        );
    }
    let (_, client) = stub(200, "not json");
    assert!(matches!(
        block_on(client.fetch_queries(&[test_data::query()])),
        Err(GitHubClientError::Transport(_))
    ));
}

#[test]
fn viewer_login_throws_graph_ql_error_when_data_is_null() {
    let (_, client) = stub(
        200,
        r#"{"data": null, "errors": [{"message": "a"}, {"message": "b"}]}"#,
    );

    assert_eq!(
        block_on(client.viewer_login()),
        Err(GitHubClientError::GraphQl(vec![
            "a".to_owned(),
            "b".to_owned()
        ]))
    );
}

#[test]
fn data_without_errors_key_has_no_messages() {
    let (_, client) = stub(200, r#"{"data": null}"#);

    assert_eq!(
        block_on(client.fetch_queries(&[test_data::query()])),
        Err(GitHubClientError::GraphQl(Vec::new()))
    );
}

#[test]
fn status_check_passes_success_and_not_modified() {
    for status in [200, 201, 202, 204, 205, 299, 304] {
        assert_eq!(
            GitHubClient::check_status(&response(status, &[], Vec::new())),
            Ok(()),
            "{status}"
        );
    }
}

#[test]
fn status_check_maps_other_statuses() {
    for status in [199, 300, 301, 303, 305, 400, 404, 500, 503] {
        assert_eq!(
            GitHubClient::check_status(&response(status, &[], Vec::new())),
            Err(GitHubClientError::Http { status }),
            "{status}"
        );
    }
    assert_eq!(
        GitHubClient::check_status(&response(401, &[], Vec::new())),
        Err(GitHubClientError::Unauthorized)
    );
}

#[test]
fn rate_limit_reset_is_read_for_403_and_429() {
    for status in [403, 429] {
        let reset = |headers: &[(&str, &str)]| {
            GitHubClient::check_status(&response(status, headers, Vec::new()))
        };

        assert_eq!(
            reset(&[("x-ratelimit-reset", "1780000000")]),
            Err(GitHubClientError::RateLimited {
                reset_at: Some(test_data::at(1_780_000_000))
            }),
            "ヘッダー名の大文字小文字は区別しない"
        );
        assert_eq!(
            reset(&[]),
            Err(GitHubClientError::RateLimited { reset_at: None }),
            "ヘッダーがなければ解除時刻は不明"
        );
        assert_eq!(
            reset(&[("X-RateLimit-Reset", "soon")]),
            Err(GitHubClientError::RateLimited { reset_at: None }),
            "数値でなければ解除時刻は不明"
        );
    }
}

#[test]
fn partial_error_without_matching_path_uses_the_first_message() {
    let body = r#"
    {"data": {"q0": {"nodes": []}, "q1": null},
     "errors": [{"message": "other", "path": ["q9"]}, {"message": "second"}]}
    "#;

    let results = fetch(body);

    assert_eq!(results[1].items, None);
    assert_eq!(results[1].error_message.as_deref(), Some("other"));
}

#[test]
fn partial_error_matches_the_alias_of_the_failed_query_not_the_first_error() {
    let body = r#"
    {"data": {"q0": null, "q1": null},
     "errors": [{"message": "for q1", "path": ["q1"]}, {"message": "for q0", "path": ["q0", 3, "nodes"]}]}
    "#;

    let results = fetch(body);

    assert_eq!(results[0].error_message.as_deref(), Some("for q0"));
    assert_eq!(results[1].error_message.as_deref(), Some("for q1"));
}

#[test]
fn partial_error_path_ignores_non_string_head() {
    let body = r#"
    {"data": {"q0": {"nodes": []}, "q1": null},
     "errors": [{"message": "indexed", "path": [1, "q1"]}, {"message": "nulled", "path": [null]},
                {"message": "typed", "path": [{"a": 1}, true]}, {"message": "empty", "path": []}]}
    "#;

    let results = fetch(body);

    assert_eq!(
        results[1].error_message.as_deref(),
        Some("indexed"),
        "先頭が文字列でなければ対応付けず、全体の先頭のメッセージを使う"
    );
}

#[test]
fn null_result_without_errors_has_no_message() {
    let results = fetch(r#"{"data": {"q0": {"nodes": []}, "q1": null}}"#);

    assert_eq!(results[0].error_message, None);
    assert_eq!(
        results[1],
        QueryFetchResult {
            items: None,
            error_message: None
        }
    );
}

#[test]
fn missing_alias_is_a_failed_query() {
    let results = fetch(r#"{"data": {"q1": {"nodes": []}}, "errors": [{"message": "lost"}]}"#);

    assert_eq!(results.len(), 2);
    assert_eq!(results[0].items, None);
    assert_eq!(results[0].error_message.as_deref(), Some("lost"));
    assert_eq!(results[1].items, Some(Vec::new()));
}

#[test]
fn error_with_non_array_path_fails_the_whole_response() {
    let (_, client) = stub(
        200,
        r#"{"data": {"q0": null}, "errors": [{"message": "x", "path": "q0"}]}"#,
    );

    assert!(matches!(
        block_on(client.fetch_queries(&configs()[..1])),
        Err(GitHubClientError::Transport(_))
    ));
}

#[test]
fn result_count_follows_the_configs() {
    let body = r#"{"data": {"q0": {"nodes": []}, "q1": {"nodes": []}, "q2": {"nodes": []}}}"#;
    let (_, client) = stub(200, body);

    let results = block_on(client.fetch_queries(&configs())).unwrap();

    assert_eq!(results.len(), 2, "configsより多いエイリアスは無視する");
}

const SWIFT_DOCUMENT_FOR_TWO_QUERIES: &str = r#"query($q0: String!, $q1: String!) {
  q0: search(query: $q0, type: ISSUE, first: 30) { nodes { __typename ...prFields ...issueFields } }
  q1: search(query: $q1, type: ISSUE, first: 30) { nodes { __typename ...prFields ...issueFields } }
}
fragment commentFields on Comment {
  id bodyText viewerDidAuthor createdAt
  author { login }
}
fragment prFields on PullRequest {
  id title url number updatedAt isDraft
  repository { nameWithOwner }
  labels(first: 10) { nodes { name color } }
  reviewDecision
  reviewRequests(first: 10) { nodes { requestedReviewer {
    ... on User { login avatarUrl }
    ... on Team { name }
  } } }
  latestOpinionatedReviews(first: 10) { nodes { state author { login avatarUrl } } }
  commits(last: 1) { nodes { commit { statusCheckRollup {
    state
    contexts(first: 100) {
      totalCount
      nodes {
        __typename
        ... on CheckRun {
          name status conclusion startedAt detailsUrl
          checkSuite { workflowRun { workflow { name } } }
        }
        ... on StatusContext { context state createdAt targetUrl }
      }
    }
  } } } }
  comments(last: 1) { nodes { ...commentFields url } }
  reviews(last: 1) { nodes {
    ...commentFields url state
    comments(last: 1) { nodes { bodyText url author { login } } }
  } }
}
fragment issueFields on Issue {
  id title url number updatedAt
  repository { nameWithOwner }
  labels(first: 10) { nodes { name color } }
  comments(last: 1) { nodes { ...commentFields url } }
}"#;

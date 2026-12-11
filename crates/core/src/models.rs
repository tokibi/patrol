//! Models for PRs, issues and so on fetched by polling. The stored form (JSON) has the same keys and structure as the Swift version's Codable output.
//!
//! Following Swift's synthesized Codable, a missing `Option` key is read as `nil`, and a `nil` is not written.
//! A missing key that is not an `Option` makes reading fail.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use url::Url;

use crate::ids::{HostId, QueryId};

/// A label on a PR/issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelTag {
    pub name: String,
    /// The GitHub label color (6-digit hex without #)
    pub color_hex: String,
}

/// A snapshot of the one latest comment on an item. Used for diff detection of new comments.
/// Shared by both streams: conversation comments (IssueComment) and review submissions (PullRequestReview).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestComment {
    /// The GraphQL global id of the comment/review. Diff detection works on changes of this id
    pub id: String,
    pub author: String,
    /// An excerpt of bodyText truncated on the client side
    pub excerpt: String,
    /// The URL of the comment position (with an anchor)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<Url>,
    /// Whether the user posted it (GraphQL viewerDidAuthor). When true, diff detection does not fire
    pub is_mine: bool,
    /// Used to choose the newer one when both streams change at the same time
    #[serde(with = "crate::date")]
    pub created_at: DateTime<Utc>,
}

/// Corresponds to GraphQL `StatusState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CiState {
    Success,
    Failure,
    Pending,
    Error,
    Expected,
    None,
}

/// Corresponds to GraphQL `PullRequestReviewDecision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
    None,
}

/// Normalizes both CheckRun (status+conclusion) and StatusContext (state) into these 5 values.
/// Following the coloring policy (color = action needed), every outcome that needs action is classified as failure
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum CheckState {
    Success,
    Failure,
    Pending,
    Skipped,
    Cancelled,
}

impl CheckState {
    /// From CheckRun. If it is not complete (status != COMPLETED), conclusion does not exist yet, so it is pending
    pub fn from_check_run(status: Option<&str>, conclusion: Option<&str>) -> Self {
        if status != Some("COMPLETED") {
            return Self::Pending;
        }
        match conclusion {
            Some("SUCCESS") => Self::Success,
            Some("FAILURE" | "TIMED_OUT" | "STARTUP_FAILURE" | "ACTION_REQUIRED") => Self::Failure,
            Some("CANCELLED") => Self::Cancelled,
            // SKIPPED / NEUTRAL / STALE / unknown
            _ => Self::Skipped,
        }
    }

    /// From StatusContext.
    pub fn from_status_context(state: Option<&str>) -> Self {
        match state {
            Some("SUCCESS") => Self::Success,
            Some("FAILURE" | "ERROR") => Self::Failure,
            // PENDING / EXPECTED / unknown
            _ => Self::Pending,
        }
    }

    /// The order of the list. The reason to expand it is to see which one failed, so action-needed comes first
    pub fn triage_rank(self) -> u8 {
        match self {
            Self::Failure => 0,
            Self::Pending => 1,
            Self::Cancelled => 2,
            Self::Success => 3,
            Self::Skipped => 4,
        }
    }
}

/// One check of a PR (a GitHub Actions CheckRun, or an external CI commit status).
/// ciState is based on the rollup's aggregate value, and corrected only when it contradicts the whole breakdown. This is that breakdown
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// The display name. From GitHub Actions it is "workflow name / job name", and for a commit status it is the context
    pub name: String,
    pub state: CheckState,
    /// The result page of the job (the detailsUrl of CheckRun / the targetUrl of StatusContext)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<Url>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum ReviewerState {
    /// Review requested (including re-requests)
    Requested,
    Approved,
    ChangesRequested,
    Commented,
}

/// The state of one reviewer involved in the PR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reviewer {
    pub login: String,
    #[serde(rename = "avatarURL", default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<Url>,
    pub state: ReviewerState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub id: String,
    pub title: String,
    pub url: Url,
    /// In "owner/name" form
    pub repository: String,
    pub number: i64,
    #[serde(with = "crate::date")]
    pub updated_at: DateTime<Utc>,
    pub is_draft: bool,
    pub ci_state: CiState,
    /// The breakdown of ciState (at most 100 are fetched per PR). The current checks, without past runs of the same display name
    pub checks: Vec<Check>,
    /// The total of checks that can be shown and checks that are not fetched or cannot be interpreted. If it is larger than checks.count, the breakdown is missing some
    pub checks_total_count: i64,
    pub review_decision: ReviewDecision,
    /// Reviewed (excluding re-requested) first, requested after
    pub reviewers: Vec<Reviewer>,
    pub labels: Vec<LabelTag>,
    /// The latest comment in the conversation (for comment diff detection)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_comment: Option<LatestComment>,
    /// The latest review submission whose state is COMMENTED (a summary comment, an implicit review)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_commented_review: Option<LatestComment>,
}

impl PullRequest {
    pub fn is_ci_failing(&self) -> bool {
        matches!(self.ci_state, CiState::Failure | CiState::Error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub id: String,
    pub title: String,
    pub url: Url,
    /// In "owner/name" form
    pub repository: String,
    pub number: i64,
    #[serde(with = "crate::date")]
    pub updated_at: DateTime<Utc>,
    pub labels: Vec<LabelTag>,
    /// The latest comment in the conversation (for comment diff detection)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_comment: Option<LatestComment>,
}

/// An item of a query. A search expression can match both PRs and issues.
///
/// Stored as discriminated JSON (`{"type": "pullRequest", "value": {...}}`).
/// Adding or renaming a case after saving would make old data impossible to decode, so the key names are fixed
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum WorkItem {
    /// Both are large, so they are boxed to keep the enum small
    PullRequest(Box<PullRequest>),
    Issue(Box<Issue>),
}

impl WorkItem {
    pub fn id(&self) -> &str {
        match self {
            Self::PullRequest(pr) => &pr.id,
            Self::Issue(issue) => &issue.id,
        }
    }

    pub fn pull_request(&self) -> Option<&PullRequest> {
        match self {
            Self::PullRequest(pr) => Some(pr),
            Self::Issue(_) => None,
        }
    }
}

/// The kind of failure of the host being fetched from. The UI decides the text
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum HostErrorKind {
    Auth,
    RateLimited,
    Network,
}

impl HostErrorKind {
    /// The mapping to the short Japanese messages that the Swift version and the pre-migration Rust version wrote to `snapshot.v1`
    const LEGACY_LABELS: [(&'static str, Self); 3] = [
        ("認証エラー", Self::Auth),
        ("レート制限中", Self::RateLimited),
        ("接続エラー", Self::Network),
    ];

    /// Decides the kind from a message in the old format. If it matches none, `Network`
    fn from_legacy_label(label: &str) -> Self {
        Self::LEGACY_LABELS
            .iter()
            .find_map(|(text, kind)| (*text == label).then_some(*kind))
            .unwrap_or(Self::Network)
    }
}

/// A query fetch error
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QueryError {
    /// A search error for this query that GitHub returned. The text is GitHub's
    Search { message: String },
    /// A failure of the host being fetched from. The previous result is being shown
    Host {
        kind: HostErrorKind,
        hostname: String,
    },
    /// The host being fetched from is not in the host list
    HostNotFound,
}

impl QueryError {
    /// Remaps from a message in the old format (`errorMessage`).
    /// `ホストが見つかりません` is `HostNotFound`, `<short message>(<host name>)` is `Host`, and anything else is GitHub's message
    fn from_legacy_message(message: String) -> Self {
        if message == "ホストが見つかりません" {
            return Self::HostNotFound;
        }
        for (label, kind) in HostErrorKind::LEGACY_LABELS {
            let hostname = message
                .strip_prefix(label)
                .and_then(|rest| rest.strip_prefix('('))
                .and_then(|rest| rest.strip_suffix(')'));
            if let Some(hostname) = hostname {
                return Self::Host {
                    kind,
                    hostname: hostname.to_owned(),
                };
            }
        }
        Self::Search { message }
    }
}

/// The state of one query at a tick. The id corresponds to `QueryConfig.id`.
///
/// Writes the new format (`error`). Reading also accepts the old format (`errorMessage`) that the Swift version and the pre-migration Rust version wrote
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "QuerySnapshotWire")]
pub struct QuerySnapshot {
    pub id: QueryId,
    pub items: Vec<WorkItem>,
    /// A fetch error of this query only, such as an invalid search expression (other queries keep working)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<QueryError>,
}

/// For reading `QuerySnapshot`. Remaps old-format keys here
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuerySnapshotWire {
    id: QueryId,
    items: Vec<WorkItem>,
    #[serde(default)]
    error: Option<QueryError>,
    #[serde(default)]
    error_message: Option<String>,
}

impl From<QuerySnapshotWire> for QuerySnapshot {
    fn from(wire: QuerySnapshotWire) -> Self {
        Self {
            id: wire.id,
            items: wire.items,
            error: wire
                .error
                .or_else(|| wire.error_message.map(QueryError::from_legacy_message)),
        }
    }
}

/// A host that is failing to fetch. The UI uses it to show that "the previous content is being shown".
///
/// Writes the new format (`kind`). Reading also accepts the old format (`message`: a short Japanese message)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "HostIssueWire")]
pub struct HostIssue {
    #[serde(rename = "hostID")]
    pub host_id: HostId,
    pub hostname: String,
    pub kind: HostErrorKind,
}

/// For reading `HostIssue`. Remaps old-format keys here
#[derive(Deserialize)]
struct HostIssueWire {
    #[serde(rename = "hostID")]
    host_id: HostId,
    hostname: String,
    #[serde(default)]
    kind: Option<HostErrorKind>,
    #[serde(default)]
    message: Option<String>,
}

impl From<HostIssueWire> for HostIssue {
    fn from(wire: HostIssueWire) -> Self {
        Self {
            host_id: wire.host_id,
            hostname: wire.hostname,
            kind: wire.kind.unwrap_or_else(|| {
                HostErrorKind::from_legacy_label(wire.message.as_deref().unwrap_or_default())
            }),
        }
    }
}

/// The complete state of what is watched, fetched in one poll. It is the input of diff detection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// In the order of the query definitions (configs)
    pub queries: Vec<QuerySnapshot>,
    /// The hosts that failed to fetch in this tick (in hostname order). Queries of those hosts keep the previous value
    pub host_issues: Vec<HostIssue>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data;

    #[test]
    fn is_ci_failing_is_true_for_failure_and_error() {
        assert!(test_data::pr_with_ci(CiState::Failure).is_ci_failing());
        assert!(test_data::pr_with_ci(CiState::Error).is_ci_failing());
    }

    #[test]
    fn is_ci_failing_is_false_for_non_failing_states() {
        for state in [
            CiState::Success,
            CiState::Pending,
            CiState::Expected,
            CiState::None,
        ] {
            assert!(!test_data::pr_with_ci(state).is_ci_failing(), "{state:?}");
        }
    }

    fn from_raw<T: serde::de::DeserializeOwned>(raw: &str) -> Option<T> {
        serde_json::from_value(serde_json::Value::String(raw.to_owned())).ok()
    }

    #[test]
    fn ci_state_raw_values_match_graph_ql_enums() {
        assert_eq!(from_raw("SUCCESS"), Some(CiState::Success));
        assert_eq!(from_raw("FAILURE"), Some(CiState::Failure));
        assert_eq!(from_raw("PENDING"), Some(CiState::Pending));
        assert_eq!(from_raw("ERROR"), Some(CiState::Error));
        assert_eq!(from_raw("EXPECTED"), Some(CiState::Expected));
        assert_eq!(from_raw("NONE"), Some(CiState::None));
        assert_eq!(from_raw::<CiState>("success"), None);
    }

    #[test]
    fn review_decision_raw_values_match_graph_ql_enums() {
        assert_eq!(from_raw("APPROVED"), Some(ReviewDecision::Approved));
        assert_eq!(
            from_raw("CHANGES_REQUESTED"),
            Some(ReviewDecision::ChangesRequested)
        );
        assert_eq!(
            from_raw("REVIEW_REQUIRED"),
            Some(ReviewDecision::ReviewRequired)
        );
        assert_eq!(from_raw("NONE"), Some(ReviewDecision::None));
    }

    #[test]
    fn check_state_from_check_run_uses_conclusion_only_when_completed() {
        let completed =
            |conclusion| CheckState::from_check_run(Some("COMPLETED"), Some(conclusion));
        assert_eq!(completed("SUCCESS"), CheckState::Success);
        assert_eq!(completed("FAILURE"), CheckState::Failure);
        assert_eq!(completed("TIMED_OUT"), CheckState::Failure);
        assert_eq!(completed("STARTUP_FAILURE"), CheckState::Failure);
        // An outcome that needs action is classified as a failure (color = action needed)
        assert_eq!(completed("ACTION_REQUIRED"), CheckState::Failure);
        assert_eq!(completed("CANCELLED"), CheckState::Cancelled);
        assert_eq!(completed("SKIPPED"), CheckState::Skipped);
        assert_eq!(completed("NEUTRAL"), CheckState::Skipped);
        // When not complete, there is no conclusion yet (not trusted)
        assert_eq!(
            CheckState::from_check_run(Some("IN_PROGRESS"), None),
            CheckState::Pending
        );
        assert_eq!(
            CheckState::from_check_run(Some("QUEUED"), None),
            CheckState::Pending
        );
        assert_eq!(
            CheckState::from_check_run(None, Some("SUCCESS")),
            CheckState::Pending
        );
    }

    #[test]
    fn check_state_from_status_context() {
        let state = |raw| CheckState::from_status_context(Some(raw));
        assert_eq!(state("SUCCESS"), CheckState::Success);
        assert_eq!(state("FAILURE"), CheckState::Failure);
        assert_eq!(state("ERROR"), CheckState::Failure);
        assert_eq!(state("PENDING"), CheckState::Pending);
        assert_eq!(state("EXPECTED"), CheckState::Pending);
        assert_eq!(CheckState::from_status_context(None), CheckState::Pending);
    }

    /// WorkItemTests (in the Swift version they are in QueriesTests.swift)
    #[test]
    fn id_and_pull_request_accessor() {
        let pr = test_data::pr();
        let issue = test_data::issue();

        assert_eq!(WorkItem::PullRequest(Box::new(pr.clone())).id(), "PR_1");
        assert_eq!(WorkItem::Issue(Box::new(issue.clone())).id(), "I_1");
        assert_eq!(
            WorkItem::PullRequest(Box::new(pr.clone())).pull_request(),
            Some(&pr)
        );
        assert_eq!(WorkItem::Issue(Box::new(issue)).pull_request(), None);
    }

    /// The structure of the stored JSON (key names, discriminators, omitted keys) is the same as the Swift version's
    #[test]
    fn work_item_json_shape_matches_swift_codable() {
        let comment = test_data::latest_comment();
        let pr = PullRequest {
            reviewers: vec![Reviewer {
                login: "bob".to_owned(),
                avatar_url: None,
                state: ReviewerState::ChangesRequested,
            }],
            checks: vec![Check {
                name: "build / test".to_owned(),
                state: CheckState::Cancelled,
                url: None,
            }],
            checks_total_count: 1,
            latest_comment: Some(comment.clone()),
            ..test_data::pr()
        };

        let json = serde_json::to_value(WorkItem::PullRequest(Box::new(pr))).unwrap();

        assert_eq!(json["type"], "pullRequest");
        let value = &json["value"];
        assert_eq!(value["ciState"], "NONE");
        assert_eq!(value["reviewDecision"], "NONE");
        assert_eq!(value["isDraft"], false);
        assert_eq!(value["checksTotalCount"], 1);
        assert_eq!(value["checks"][0]["state"], "cancelled");
        assert_eq!(value["reviewers"][0]["state"], "changesRequested");
        // A nil Optional is omitted along with its key (Swift's synthesized Encodable)
        assert!(value["checks"][0].get("url").is_none());
        assert!(value["reviewers"][0].get("avatarURL").is_none());
        assert!(value.get("latestCommentedReview").is_none());
        assert_eq!(value["latestComment"]["isMine"], false);
        assert_eq!(value["latestComment"]["id"], comment.id);
        let issue = serde_json::to_value(WorkItem::Issue(Box::new(test_data::issue()))).unwrap();
        assert_eq!(issue["type"], "issue");
        assert_eq!(issue["value"]["number"], 34);
        assert!(issue["value"].get("latestComment").is_none());
    }

    #[test]
    fn avatar_url_uses_the_swift_key_spelling() {
        let reviewer = Reviewer {
            login: "alice".to_owned(),
            avatar_url: Some(test_data::url("https://avatars.githubusercontent.com/u/1")),
            state: ReviewerState::Requested,
        };

        let json = serde_json::to_value(&reviewer).unwrap();

        assert_eq!(
            json["avatarURL"],
            "https://avatars.githubusercontent.com/u/1"
        );
        assert_eq!(json["state"], "requested");
        let decoded: Reviewer = serde_json::from_value(json).unwrap();
        assert_eq!(decoded, reviewer);
    }

    #[test]
    fn snapshot_round_trips_and_uses_swift_keys() {
        let snapshot = Snapshot {
            queries: vec![
                QuerySnapshot {
                    items: vec![
                        WorkItem::PullRequest(Box::new(test_data::pr())),
                        WorkItem::Issue(Box::new(test_data::issue())),
                    ],
                    ..test_data::query_snapshot()
                },
                QuerySnapshot {
                    id: QueryId::from_u128(0xABCDEF),
                    items: Vec::new(),
                    error: Some(QueryError::Search {
                        message: "invalid query".to_owned(),
                    }),
                },
            ],
            host_issues: vec![HostIssue {
                host_id: HostId::from_u128(0x9DA9DE28_0001_4000_8000_000000000001),
                hostname: "github.com".to_owned(),
                kind: HostErrorKind::Network,
            }],
        };

        let json = serde_json::to_value(&snapshot).unwrap();

        assert_eq!(
            json["queries"][0]["id"],
            "00000000-0000-0000-0000-000000000001"
        );
        assert_eq!(
            json["queries"][1]["id"],
            "00000000-0000-0000-0000-000000ABCDEF"
        );
        assert_eq!(
            json["queries"][1]["error"],
            serde_json::json!({"type": "search", "message": "invalid query"})
        );
        assert!(json["queries"][0].get("error").is_none());
        assert!(json["queries"][1].get("errorMessage").is_none());
        assert_eq!(json["hostIssues"][0]["kind"], "network");
        assert!(json["hostIssues"][0].get("message").is_none());
        assert_eq!(
            json["hostIssues"][0]["hostID"],
            "9DA9DE28-0001-4000-8000-000000000001"
        );
        let decoded: Snapshot = serde_json::from_value(json).unwrap();
        assert_eq!(decoded, snapshot);
        assert_eq!(Snapshot::default().queries, Vec::<QuerySnapshot>::new());
    }

    #[test]
    fn reads_the_legacy_host_issue_message() {
        let read = |message: &str| -> HostErrorKind {
            let json = format!(
                r#"{{"hostID": "9DA9DE28-0001-4000-8000-000000000001", "hostname": "h", "message": "{message}"}}"#
            );
            serde_json::from_str::<HostIssue>(&json).unwrap().kind
        };
        assert_eq!(read("認証エラー"), HostErrorKind::Auth);
        assert_eq!(read("レート制限中"), HostErrorKind::RateLimited);
        assert_eq!(read("接続エラー"), HostErrorKind::Network);
        assert_eq!(read("想定外の文言"), HostErrorKind::Network);
    }

    #[test]
    fn reads_the_new_host_issue_kind() {
        let json = r#"{"hostID": "9DA9DE28-0001-4000-8000-000000000001", "hostname": "h", "kind": "rateLimited"}"#;
        let issue: HostIssue = serde_json::from_str(json).unwrap();
        assert_eq!(issue.kind, HostErrorKind::RateLimited);
    }

    #[test]
    fn reads_the_legacy_query_error_message() {
        let read = |message: &str| -> Option<QueryError> {
            let json = format!(
                r#"{{"id": "00000000-0000-0000-0000-000000000001", "items": [], "errorMessage": "{message}"}}"#
            );
            serde_json::from_str::<QuerySnapshot>(&json).unwrap().error
        };
        assert_eq!(
            read("ホストが見つかりません"),
            Some(QueryError::HostNotFound)
        );
        for (label, kind) in [
            ("認証エラー", HostErrorKind::Auth),
            ("レート制限中", HostErrorKind::RateLimited),
            ("接続エラー", HostErrorKind::Network),
        ] {
            assert_eq!(
                read(&format!("{label}(ghes.example.com)")),
                Some(QueryError::Host {
                    kind,
                    hostname: "ghes.example.com".to_owned()
                })
            );
        }
        assert_eq!(
            read("検索式が不正です"),
            Some(QueryError::Search {
                message: "検索式が不正です".to_owned()
            })
        );
        assert_eq!(
            read("接続エラー(x"),
            Some(QueryError::Search {
                message: "接続エラー(x".to_owned()
            })
        );
    }

    #[test]
    fn reads_the_new_query_error_shapes() {
        let read = |error: &str| -> Option<QueryError> {
            let json = format!(
                r#"{{"id": "00000000-0000-0000-0000-000000000001", "items": [], "error": {error}}}"#
            );
            serde_json::from_str::<QuerySnapshot>(&json).unwrap().error
        };
        assert_eq!(
            read(r#"{"type": "hostNotFound"}"#),
            Some(QueryError::HostNotFound)
        );
        assert_eq!(
            read(r#"{"type": "host", "kind": "auth", "hostname": "h"}"#),
            Some(QueryError::Host {
                kind: HostErrorKind::Auth,
                hostname: "h".to_owned()
            })
        );
        assert_eq!(
            read(r#"{"type": "search", "message": "m"}"#),
            Some(QueryError::Search {
                message: "m".to_owned()
            })
        );
    }

    /// JSON written by Swift (dates as a Double of seconds from the reference date, UUIDs in uppercase) can be read as it is
    #[test]
    fn reads_json_as_written_by_the_swift_encoder() {
        let swift_json = r#"{
            "type": "issue",
            "value": {
                "id": "I_1", "title": "Something is broken",
                "url": "https://github.com/octocat/hello/issues/34",
                "repository": "octocat/hello", "number": 34,
                "updatedAt": 721692800,
                "labels": [{"name": "bug", "colorHex": "d73a4a"}],
                "latestComment": {
                    "id": "IC_1", "author": "alice", "excerpt": "nice work",
                    "url": "https://github.com/octocat/hello/pull/12#issuecomment-IC_1",
                    "isMine": false, "createdAt": 721692900.5
                }
            }
        }"#;

        let item: WorkItem = serde_json::from_str(swift_json).unwrap();

        let WorkItem::Issue(issue) = item else {
            panic!("issueのはず");
        };
        assert_eq!(issue.updated_at, test_data::at(1_700_000_000));
        assert_eq!(issue.labels[0].color_hex, "d73a4a");
        let comment = issue.latest_comment.unwrap();
        assert_eq!(comment.created_at.timestamp(), 1_700_000_100);
        assert_eq!(comment.created_at.timestamp_subsec_millis(), 500);
    }

    #[test]
    fn rejects_unknown_work_item_type_and_missing_required_keys() {
        assert!(serde_json::from_str::<WorkItem>(r#"{"type":"discussion","value":{}}"#).is_err());
        // A missing non-Optional key (such as checks) makes reading fail, the same as Swift
        let mut value = serde_json::to_value(test_data::pr()).unwrap();
        value.as_object_mut().unwrap().remove("checks");
        assert!(serde_json::from_value::<PullRequest>(value).is_err());
    }

    #[test]
    fn triage_rank_puts_actionable_states_first() {
        let ranked = [
            CheckState::Failure,
            CheckState::Pending,
            CheckState::Cancelled,
            CheckState::Success,
            CheckState::Skipped,
        ];
        let ranks: Vec<u8> = ranked.iter().map(|state| state.triage_rank()).collect();
        assert_eq!(ranks, [0, 1, 2, 3, 4]);
    }
}

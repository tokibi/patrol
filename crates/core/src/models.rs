//! ポーリングで取得するPR・issueなどのモデル。保存形式(JSON)はSwift版のCodable出力と同じキー・構造。
//!
//! Swiftの合成Codableに合わせ、`Option` のキーは欠落を `nil` として読み、`nil` のときは書き出さない。
//! `Option` でないキーの欠落は読み込みの失敗になる。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use url::Url;

use crate::ids::{HostId, QueryId};

/// PR/issueに付いたラベル。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelTag {
    pub name: String,
    /// GitHubのラベル色(#なしの6桁hex)
    pub color_hex: String,
}

/// アイテムに付いた最新コメント1件のスナップショット。新規コメントの差分検出に使う。
/// 会話コメント(IssueComment)とレビュー提出(PullRequestReview)の両ストリームで共用する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestComment {
    /// コメント/レビューのGraphQL global id。差分検出はこのidの変化で行う
    pub id: String,
    pub author: String,
    /// bodyTextをクライアント側で切り詰めた抜粋
    pub excerpt: String,
    /// コメント位置(アンカー付き)のURL
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<Url>,
    /// 自分が投稿したか(GraphQLのviewerDidAuthor)。真の場合、差分検出は発火しない
    pub is_mine: bool,
    /// 両ストリームが同時に変化した場合に、新しい方を選ぶために使う
    #[serde(with = "crate::date")]
    pub created_at: DateTime<Utc>,
}

/// GraphQLの `StatusState` に対応。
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

/// GraphQLの `PullRequestReviewDecision` に対応。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
    None,
}

/// CheckRun(status+conclusion)とStatusContext(state)の両方をこの5値に正規化する。
/// 彩色方針(色=要行動)に合わせ、対応が必要な結末はすべてfailureに分類する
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
    /// CheckRunから。未完了(status != COMPLETED)の場合はconclusionがまだ存在しないため、pendingとする
    pub fn from_check_run(status: Option<&str>, conclusion: Option<&str>) -> Self {
        if status != Some("COMPLETED") {
            return Self::Pending;
        }
        match conclusion {
            Some("SUCCESS") => Self::Success,
            Some("FAILURE" | "TIMED_OUT" | "STARTUP_FAILURE" | "ACTION_REQUIRED") => Self::Failure,
            Some("CANCELLED") => Self::Cancelled,
            // SKIPPED / NEUTRAL / STALE / 未知
            _ => Self::Skipped,
        }
    }

    /// StatusContextから。
    pub fn from_status_context(state: Option<&str>) -> Self {
        match state {
            Some("SUCCESS") => Self::Success,
            Some("FAILURE" | "ERROR") => Self::Failure,
            // PENDING / EXPECTED / 未知
            _ => Self::Pending,
        }
    }

    /// 一覧の並び順。展開する動機は「どれが失敗したか」であるため、要行動が先頭に来る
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

/// PRの1つのcheck(GitHub ActionsのCheckRun、または外部CIのcommit status)。
/// ciStateはrollupの集約値を基本とし、全内訳と矛盾する場合のみ補正する。こちらはその内訳
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// 表示名。GitHub Actions由来は「ワークフロー名 / ジョブ名」、commit statusはcontext
    pub name: String,
    pub state: CheckState,
    /// ジョブの結果ページ(CheckRunのdetailsUrl / StatusContextのtargetUrl)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<Url>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum ReviewerState {
    /// レビュー依頼中(再依頼を含む)
    Requested,
    Approved,
    ChangesRequested,
    Commented,
}

/// PRに関わるレビュワー1人分の状態。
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
    /// "owner/name" 形式
    pub repository: String,
    pub number: i64,
    #[serde(with = "crate::date")]
    pub updated_at: DateTime<Utc>,
    pub is_draft: bool,
    pub ci_state: CiState,
    /// ciStateの内訳(取得は1PRあたり100件まで)。同じ表示名の過去runを除いた現在のcheck
    pub checks: Vec<Check>,
    /// 表示できるcheckと未取得・解釈不能なcheckの合計。checks.countより大きい場合は内訳が欠けている
    pub checks_total_count: i64,
    pub review_decision: ReviewDecision,
    /// レビュー済み(再依頼中を除く)が先、依頼中が後
    pub reviewers: Vec<Reviewer>,
    pub labels: Vec<LabelTag>,
    /// 会話欄の最新コメント(コメント差分検出用)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_comment: Option<LatestComment>,
    /// 最新のレビュー提出のうちstate=COMMENTEDのもの(まとめコメント・暗黙レビュー)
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
    /// "owner/name" 形式
    pub repository: String,
    pub number: i64,
    #[serde(with = "crate::date")]
    pub updated_at: DateTime<Utc>,
    pub labels: Vec<LabelTag>,
    /// 会話欄の最新コメント(コメント差分検出用)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_comment: Option<LatestComment>,
}

/// クエリのアイテム。検索式はPRとissueのどちらもマッチしうる。
///
/// 判別子付きJSON(`{"type": "pullRequest", "value": {...}}`)で保存する。
/// 保存後にケースを追加/リネームすると旧データを復号できなくなるため、キー名は固定する
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum WorkItem {
    /// どちらも大きいため、`Box` にして列挙体を小さく保つ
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

/// 取得先ホストの障害の種類。文言はUIが決める
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum HostErrorKind {
    Auth,
    RateLimited,
    Network,
}

impl HostErrorKind {
    /// Swift版と、移行前のRust版が `snapshot.v1` に書いた、日本語の短い文言との対応
    const LEGACY_LABELS: [(&'static str, Self); 3] = [
        ("認証エラー", Self::Auth),
        ("レート制限中", Self::RateLimited),
        ("接続エラー", Self::Network),
    ];

    /// 旧形式の文言から種類を決める。どれでもなければ `Network`
    fn from_legacy_label(label: &str) -> Self {
        Self::LEGACY_LABELS
            .iter()
            .find_map(|(text, kind)| (*text == label).then_some(*kind))
            .unwrap_or(Self::Network)
    }
}

/// クエリの取得のエラー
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
    /// GitHubが返した、このクエリの検索のエラー。文言はGitHubのもの
    Search { message: String },
    /// 取得先ホストの障害。前回の結果を表示している
    Host {
        kind: HostErrorKind,
        hostname: String,
    },
    /// 取得先ホストがホスト一覧にない
    HostNotFound,
}

impl QueryError {
    /// 旧形式(`errorMessage`)の文言から読み替える。
    /// `ホストが見つかりません` は `HostNotFound`、`<短い文言>(<ホスト名>)` は `Host`、それ以外はGitHubの文言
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

/// あるtickでの1クエリの状態。idは `QueryConfig.id` に対応する。
///
/// 書き出しは新形式(`error`)。読み込みは、Swift版と移行前のRust版が書いた旧形式(`errorMessage`)も受け付ける
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "QuerySnapshotWire")]
pub struct QuerySnapshot {
    pub id: QueryId,
    pub items: Vec<WorkItem>,
    /// 検索式不正等、このクエリのみの取得エラー(他クエリは動作継続)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<QueryError>,
}

/// `QuerySnapshot` の読み込み用。旧形式のキーをここで読み替える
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

/// 取得に失敗しているホスト。UIが「前回の内容を表示中」であることを示すのに使う。
///
/// 書き出しは新形式(`kind`)。読み込みは、旧形式(`message`: 日本語の短い文言)も受け付ける
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "HostIssueWire")]
pub struct HostIssue {
    #[serde(rename = "hostID")]
    pub host_id: HostId,
    pub hostname: String,
    pub kind: HostErrorKind,
}

/// `HostIssue` の読み込み用。旧形式のキーをここで読み替える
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

/// 1回のポーリングで取得した監視対象の完全な状態。差分検出の入力になる。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// クエリ定義(configs)の順に並ぶ
    pub queries: Vec<QuerySnapshot>,
    /// このtickで取得に失敗したホスト(hostname順)。該当ホストのクエリは前回値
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
        // 対応が必要な結末は失敗に寄せる(色=要行動)
        assert_eq!(completed("ACTION_REQUIRED"), CheckState::Failure);
        assert_eq!(completed("CANCELLED"), CheckState::Cancelled);
        assert_eq!(completed("SKIPPED"), CheckState::Skipped);
        assert_eq!(completed("NEUTRAL"), CheckState::Skipped);
        // 未完了はconclusionがまだ無い(信用しない)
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

    /// WorkItemTests(Swift版はQueriesTests.swiftにある)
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

    /// 保存されたJSONの構造(キー名・判別子・省略されるキー)がSwift版と同じであること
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
        // nilのOptionalはキーごと省略される(Swiftの合成Encodable)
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

    /// Swiftが書いたJSON(日時は参照日からの秒数のDouble、UUIDは大文字)をそのまま読める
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
        // Optionalでないキー(checksなど)の欠落は、Swiftと同じく読み込みの失敗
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

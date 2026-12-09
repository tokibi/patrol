//! GraphQLレスポンスの読み取りと、モデル(`PullRequest` / `Issue`)への正規化。
//! Swift版 `GitHubClient.swift` の `GraphQLEnvelope` 以降に対応する。
//!
//! 読み取りの規則はSwiftのDecodableに合わせる。`Option` のキーは欠落・nullを `None` とし、
//! 型が合わない値や必須キーの欠落は、レスポンス全体の読み取り失敗になる。

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::de::{value::Error as ValueError, DeserializeOwned, IntoDeserializer};
use serde::{Deserialize, Deserializer};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;
use url::Url;

use crate::models::{
    Check, CheckState, CiState, Issue, LabelTag, LatestComment, PullRequest, ReviewDecision,
    Reviewer, ReviewerState, WorkItem,
};

/// GitHubのISO 8601の日時(`2026-07-01T12:00:00Z`)。Swiftの `.iso8601` デコード戦略に対応する
#[derive(Debug, Clone, Copy)]
struct IsoDate(DateTime<Utc>);

impl<'de> Deserialize<'de> for IsoDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        DateTime::parse_from_rfc3339(&text)
            .map(|date| Self(date.with_timezone(&Utc)))
            .map_err(serde::de::Error::custom)
    }
}

/// 列挙型の生の値(`"SUCCESS"` など)から読み取る。未知の値は `None`
fn parse_raw<T: DeserializeOwned>(raw: &str) -> Option<T> {
    T::deserialize(IntoDeserializer::<ValueError>::into_deserializer(raw)).ok()
}

#[derive(Debug, Deserialize)]
pub(super) struct Envelope<D> {
    pub data: Option<D>,
    pub errors: Option<Vec<GraphQlError>>,
}

impl<D> Envelope<D> {
    pub fn error_messages(&self) -> Vec<String> {
        self.errors
            .iter()
            .flatten()
            .map(|error| error.message.clone())
            .collect()
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct GraphQlError {
    pub message: String,
    /// エラー箇所(先頭はクエリのエイリアス名)。文字列以外の要素(配列インデックス等)はNone
    path: Option<Vec<LenientString>>,
}

impl GraphQlError {
    /// `path` の先頭要素(文字列の場合のみ)
    pub fn path_head(&self) -> Option<&str> {
        self.path.as_ref()?.first()?.0.as_deref()
    }
}

/// 文字列でない要素(数値やnull)をエラーにせず `None` として読む
#[derive(Debug)]
struct LenientString(Option<String>);

impl<'de> Deserialize<'de> for LenientString {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::String(text) => Some(text),
            _ => None,
        }))
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct ViewerData {
    pub viewer: Viewer,
}

#[derive(Debug, Deserialize)]
pub(super) struct Viewer {
    pub login: String,
}

/// PRとissueのフィールドを全てoptionalで持つ共用ノード。
/// インラインフラグメント不一致の `{}` は必須フィールド欠落として除外する。
#[derive(Debug, Deserialize)]
pub(super) struct SearchResult {
    nodes: Option<Vec<Node>>,
}

impl SearchResult {
    /// __typename でPR/issueを判別する(Discussion等の未対応タイプは除外)
    pub fn work_items(&self) -> Vec<WorkItem> {
        self.nodes
            .iter()
            .flatten()
            .filter_map(|node| match node.typename.as_deref() {
                Some("PullRequest") => node
                    .pull_request()
                    .map(|pr| WorkItem::PullRequest(Box::new(pr))),
                Some("Issue") => node.issue().map(|issue| WorkItem::Issue(Box::new(issue))),
                _ => None,
            })
            .collect()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    #[serde(rename = "__typename")]
    typename: Option<String>,
    id: Option<String>,
    title: Option<String>,
    url: Option<Url>,
    number: Option<i64>,
    updated_at: Option<IsoDate>,
    is_draft: Option<bool>,
    repository: Option<Repository>,
    review_decision: Option<String>,
    labels: Option<Labels>,
    review_requests: Option<ReviewRequests>,
    latest_opinionated_reviews: Option<Reviews>,
    commits: Option<Commits>,
    comments: Option<CommentConnection>,
    reviews: Option<ReviewSubmissions>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
}

#[derive(Debug, Deserialize)]
struct Labels {
    nodes: Option<Vec<LabelNode>>,
}

#[derive(Debug, Deserialize)]
struct LabelNode {
    name: Option<String>,
    color: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Commits {
    nodes: Option<Vec<CommitNode>>,
}

#[derive(Debug, Deserialize)]
struct CommitNode {
    commit: Option<Commit>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    status_check_rollup: Option<Rollup>,
}

#[derive(Debug, Deserialize)]
struct Rollup {
    state: Option<String>,
    contexts: Option<CheckContexts>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckContexts {
    total_count: Option<i64>,
    nodes: Option<Vec<CheckContextNode>>,
}

/// CheckRunとStatusContextのフィールドを全てoptionalで持つ共用ノード。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckContextNode {
    #[serde(rename = "__typename")]
    typename: Option<String>,
    // CheckRun
    name: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    started_at: Option<IsoDate>,
    details_url: Option<Url>,
    check_suite: Option<CheckSuite>,
    // StatusContext
    context: Option<String>,
    state: Option<String>,
    created_at: Option<IsoDate>,
    target_url: Option<Url>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckSuite {
    workflow_run: Option<WorkflowRun>,
}

#[derive(Debug, Deserialize)]
struct WorkflowRun {
    workflow: Option<Workflow>,
}

#[derive(Debug, Deserialize)]
struct Workflow {
    name: Option<String>,
}

impl CheckContextNode {
    fn check(&self) -> Option<Check> {
        match self.typename.as_deref() {
            Some("CheckRun") => {
                let name = self.name.as_deref()?;
                // GitHubのChecks UIと同じ「ワークフロー名 / ジョブ名」。外部checkアプリは
                // ジョブ名のみとし、ワークフロー名とジョブ名が同じ場合も1つに畳む
                let workflow = self
                    .check_suite
                    .as_ref()
                    .and_then(|suite| suite.workflow_run.as_ref())
                    .and_then(|run| run.workflow.as_ref())
                    .and_then(|workflow| workflow.name.as_deref());
                let display_name = match workflow {
                    Some(workflow) if workflow != name => format!("{workflow} / {name}"),
                    _ => name.to_owned(),
                };
                Some(Check {
                    name: display_name,
                    state: CheckState::from_check_run(
                        self.status.as_deref(),
                        self.conclusion.as_deref(),
                    ),
                    url: self.details_url.clone(),
                })
            }
            Some("StatusContext") => {
                let context = self.context.as_ref()?;
                Some(Check {
                    name: context.clone(),
                    state: CheckState::from_status_context(self.state.as_deref()),
                    url: self.target_url.clone(),
                })
            }
            _ => None,
        }
    }

    fn occurred_at(&self) -> Option<DateTime<Utc>> {
        match self.typename.as_deref() {
            Some("CheckRun") => self.started_at.map(|date| date.0),
            Some("StatusContext") => self.created_at.map(|date| date.0),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ReviewRequests {
    nodes: Option<Vec<ReviewRequestNode>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewRequestNode {
    requested_reviewer: Option<RequestedReviewer>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestedReviewer {
    /// User
    login: Option<String>,
    /// Team
    name: Option<String>,
    avatar_url: Option<Url>,
}

#[derive(Debug, Deserialize)]
struct Reviews {
    nodes: Option<Vec<ReviewNode>>,
}

#[derive(Debug, Deserialize)]
struct ReviewNode {
    state: Option<String>,
    author: Option<Author>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Author {
    login: Option<String>,
    avatar_url: Option<Url>,
}

#[derive(Debug, Deserialize)]
struct CommentConnection {
    nodes: Option<Vec<CommentNode>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentNode {
    id: Option<String>,
    author: Option<Author>,
    body_text: Option<String>,
    url: Option<Url>,
    viewer_did_author: Option<bool>,
    created_at: Option<IsoDate>,
}

#[derive(Debug, Deserialize)]
struct ReviewSubmissions {
    nodes: Option<Vec<ReviewSubmissionNode>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewSubmissionNode {
    id: Option<String>,
    state: Option<String>,
    author: Option<Author>,
    body_text: Option<String>,
    url: Option<Url>,
    viewer_did_author: Option<bool>,
    created_at: Option<IsoDate>,
    comments: Option<CommentConnection>,
}

/// 抜粋の切り詰め(前後の空白を除去して200字まで)。字数はSwiftの `String.prefix` と同じく書記素クラスタで数える
fn excerpt(text: Option<&str>) -> String {
    text.unwrap_or_default()
        .trim()
        .graphemes(true)
        .take(200)
        .collect()
}

impl Node {
    fn label_tags(&self) -> Vec<LabelTag> {
        self.labels
            .iter()
            .filter_map(|labels| labels.nodes.as_ref())
            .flatten()
            .filter_map(|node| {
                Some(LabelTag {
                    name: node.name.clone()?,
                    color_hex: node.color.clone()?,
                })
            })
            .collect()
    }

    /// レビュー済み(再依頼中を除く)→ 依頼中 の順に統合する。
    /// 再依頼された人は reviewRequests に現れるため「依頼中」を優先する。
    fn merged_reviewers(&self) -> Vec<Reviewer> {
        let requested: Vec<Reviewer> = self
            .review_requests
            .iter()
            .filter_map(|requests| requests.nodes.as_ref())
            .flatten()
            .filter_map(|node| {
                let reviewer = node.requested_reviewer.as_ref()?;
                let login = reviewer.login.as_ref().or(reviewer.name.as_ref())?;
                Some(Reviewer {
                    login: login.clone(),
                    avatar_url: reviewer.avatar_url.clone(),
                    state: ReviewerState::Requested,
                })
            })
            .collect();
        let requested_logins: HashSet<&str> = requested
            .iter()
            .map(|reviewer| reviewer.login.as_str())
            .collect();

        let reviewed: Vec<Reviewer> = self
            .latest_opinionated_reviews
            .iter()
            .filter_map(|reviews| reviews.nodes.as_ref())
            .flatten()
            .filter_map(|node| {
                let author = node.author.as_ref()?;
                let login = author.login.as_ref()?;
                if requested_logins.contains(login.as_str()) {
                    return None;
                }
                let state = match node.state.as_deref() {
                    Some("APPROVED") => ReviewerState::Approved,
                    Some("CHANGES_REQUESTED") => ReviewerState::ChangesRequested,
                    _ => ReviewerState::Commented,
                };
                Some(Reviewer {
                    login: login.clone(),
                    avatar_url: author.avatar_url.clone(),
                    state,
                })
            })
            .collect();
        reviewed.into_iter().chain(requested).collect()
    }

    /// 会話欄の最新コメント。必須フィールド(id/createdAt)が欠けるノードはNone
    fn latest_conversation_comment(&self) -> Option<LatestComment> {
        let node = self.comments.as_ref()?.nodes.as_ref()?.first()?;
        Some(LatestComment {
            id: node.id.clone()?,
            author: node
                .author
                .as_ref()
                .and_then(|author| author.login.clone())
                .unwrap_or_default(),
            excerpt: excerpt(node.body_text.as_deref()),
            url: node.url.clone(),
            is_mine: node.viewer_did_author.unwrap_or(false),
            created_at: node.created_at?.0,
        })
    }

    /// 最新レビュー提出のうちstate=COMMENTEDのもの。本文が空の場合(インライン返信の
    /// 暗黙レビュー)は、内包コメントから抜粋・URLを取得する
    fn latest_commented_review(&self) -> Option<LatestComment> {
        let node = self.reviews.as_ref()?.nodes.as_ref()?.first()?;
        if node.state.as_deref() != Some("COMMENTED") {
            return None;
        }
        let id = node.id.clone()?;
        let created_at = node.created_at?.0;
        let body = node.body_text.as_deref().unwrap_or_default().trim();
        let nested = node
            .comments
            .as_ref()
            .and_then(|comments| comments.nodes.as_ref())
            .and_then(|nodes| nodes.first());
        let (text, url) = if body.is_empty() {
            (
                nested.and_then(|nested| nested.body_text.as_deref()),
                nested
                    .and_then(|nested| nested.url.clone())
                    .or_else(|| node.url.clone()),
            )
        } else {
            (Some(body), node.url.clone())
        };
        Some(LatestComment {
            id,
            author: node
                .author
                .as_ref()
                .and_then(|author| author.login.clone())
                .unwrap_or_default(),
            excerpt: excerpt(text),
            url,
            is_mine: node.viewer_did_author.unwrap_or(false),
            created_at,
        })
    }

    fn pull_request(&self) -> Option<PullRequest> {
        let id = self.id.clone()?;
        let title = self.title.clone()?;
        let url = self.url.clone()?;
        let number = self.number?;
        let updated_at = self.updated_at?.0;
        let repository = self.repository.as_ref()?;
        let rollup = self
            .commits
            .as_ref()
            .and_then(|commits| commits.nodes.as_ref())
            .and_then(|nodes| nodes.first())
            .and_then(|node| node.commit.as_ref())
            .and_then(|commit| commit.status_check_rollup.as_ref());
        let context_nodes: &[CheckContextNode] = rollup
            .and_then(|rollup| rollup.contexts.as_ref())
            .and_then(|contexts| contexts.nodes.as_deref())
            .unwrap_or_default();
        let total_count = rollup
            .and_then(|rollup| rollup.contexts.as_ref())
            .and_then(|contexts| contexts.total_count);

        let decoded_checks: Vec<(Check, Option<DateTime<Utc>>)> = context_nodes
            .iter()
            .filter_map(|node| node.check().map(|check| (check, node.occurred_at())))
            .collect();
        // contextsには同じworkflow/jobの過去runも残るが、表示名はworkflow名を含むため、
        // 同じ表示名ごとに実行時刻が最新のrunのみを現在のcheckとして扱う。
        // 候補はAPIの返却順に走査するため、後から来た候補は常にoffsetが大きい
        // (実行時刻が同じ、または両方とも不明なら後の方を新しいとする)
        // 表示名の同一性と順序はSwiftのStringと同じく、正準等価(NFC)で扱う
        let mut latest_by_name: HashMap<String, (&Check, Option<DateTime<Utc>>)> = HashMap::new();
        for (check, occurred_at) in &decoded_checks {
            let is_newer = match latest_by_name.get(&canonical_name(&check.name)) {
                None => true,
                Some((_, current)) => match (occurred_at, current) {
                    (Some(candidate), Some(current)) => candidate >= current,
                    (Some(_), None) => true,
                    (None, Some(_)) => false,
                    (None, None) => true,
                },
            };
            if is_newer {
                latest_by_name.insert(canonical_name(&check.name), (check, *occurred_at));
            }
        }
        // 要行動順(失敗→実行中→キャンセル→成功→スキップ)。同順位は表示名順にする。
        // 表示名はNFCで重複しないため、これで順序が一意に決まる
        let mut checks: Vec<Check> = latest_by_name
            .values()
            .map(|(check, _)| (*check).clone())
            .collect();
        checks.sort_by_cached_key(|check| (check.state.triage_rank(), canonical_name(&check.name)));

        let reported_ci_state = rollup
            .and_then(|rollup| rollup.state.as_deref())
            .and_then(parse_raw::<CiState>)
            .unwrap_or(CiState::None);
        let has_all_checks = total_count == i64::try_from(context_nodes.len()).ok()
            && decoded_checks.len() == context_nodes.len();
        let has_check = |state: CheckState| checks.iter().any(|check| check.state == state);
        // 再実行前のCANCELLEDが残ると、明示的な失敗がなくてもrollupのみが失敗に
        // なることがあるため、全内訳を解釈できた場合に限り、内訳の進行状態へ補正する
        let ci_state = if matches!(reported_ci_state, CiState::Failure | CiState::Error)
            && has_all_checks
            && !has_check(CheckState::Failure)
        {
            if has_check(CheckState::Pending) {
                CiState::Pending
            } else if has_check(CheckState::Success) {
                CiState::Success
            } else {
                reported_ci_state
            }
        } else {
            reported_ci_state
        };
        let decoded_count = i64::try_from(decoded_checks.len()).unwrap_or(i64::MAX);
        let undisplayed_check_count = (total_count.unwrap_or(decoded_count) - decoded_count).max(0);
        let checks_total_count =
            i64::try_from(checks.len()).unwrap_or(i64::MAX) + undisplayed_check_count;

        Some(PullRequest {
            id,
            title,
            url,
            repository: repository.name_with_owner.clone(),
            number,
            updated_at,
            is_draft: self.is_draft.unwrap_or(false),
            ci_state,
            checks,
            checks_total_count,
            review_decision: self
                .review_decision
                .as_deref()
                .and_then(parse_raw::<ReviewDecision>)
                .unwrap_or(ReviewDecision::None),
            reviewers: self.merged_reviewers(),
            labels: self.label_tags(),
            latest_comment: self.latest_conversation_comment(),
            latest_commented_review: self.latest_commented_review(),
        })
    }

    fn issue(&self) -> Option<Issue> {
        Some(Issue {
            id: self.id.clone()?,
            title: self.title.clone()?,
            url: self.url.clone()?,
            repository: self.repository.as_ref()?.name_with_owner.clone(),
            number: self.number?,
            updated_at: self.updated_at?.0,
            labels: self.label_tags(),
            latest_comment: self.latest_conversation_comment(),
        })
    }
}

/// Swiftの `String` の比較と同一性は、NFCに正規化したUnicodeスカラー値の並びで決まる(ロケールの照合順ではない)。
/// 正規化した文字列のRustの `str` の順序はスカラー値順に一致する。
/// 正規化しないと、分解形の「é」(`e` + U+0301)が `f` より前、合成形(U+00E9)が後ろになり、Swiftの順序とずれる
fn canonical_name(name: &str) -> String {
    name.nfc().collect()
}

#[cfg(test)]
mod tests;

//! フィード(`FeedView`)。選択中チャンネルの見出しと、クエリグループの列

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::hosts::GitHubHost;
use crate::ids::QueryId;
use crate::models::{
    Check, CheckState, CiState, Issue, LabelTag, PullRequest, QuerySnapshot, Reviewer,
    ReviewerState, WorkItem,
};
use crate::panel_state::JumpTarget;
use crate::queries::QueryConfig;

use super::sidebar::ChannelSummary;
use super::ViewContext;

/// ラベルチップを出す最大数。超えた分は件数だけ出す
const MAX_LABEL_CHIPS: usize = 4;
/// レビュワーのアバターを出す最大数。超えた分は件数だけ出す
const MAX_REVIEWER_AVATARS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct FeedView {
    pub header: FeedHeader,
    pub body: FeedBody,
    /// スクロール先。UIは該当位置へスクロールし終えたら `ClearJumpTarget` を送る
    pub jump_target: Option<JumpTarget>,
}

/// フィード列の固定見出し(チャンネル名見出し)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct FeedHeader {
    /// チャンネルが1つもなければnull
    pub channel: Option<ChannelSummary>,
    /// このチャンネル配下のクエリ数
    pub query_count: usize,
    /// 配下のクエリを横断したユニークなアイテム数(メニューバーの件数と同じ数え方)
    pub item_count: usize,
    /// アクティビティの開閉ボタンをここに出すか(アクティビティが非表示のときだけ)
    pub shows_activity_toggle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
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
pub enum FeedBody {
    Empty {
        reason: FeedEmpty,
    },
    /// クエリの設定順
    Groups {
        groups: Vec<QueryGroupView>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum FeedEmpty {
    /// チャンネルがない
    NoChannels,
    /// 選択中のチャンネルにクエリがない
    NoQueries,
}

/// フィード内の1クエリ分のまとまり
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct QueryGroupView {
    #[ts(type = "string")]
    pub id: QueryId,
    pub name: String,
    /// 既定(github.com)以外の取得元ホスト名。ツールチップや見出しのタグに使う
    pub host_label: Option<String>,
    /// GitHubの検索式。見出しのツールチップで参照する
    pub search_query: String,
    /// 取得したアイテム数(畳んでいても出す)
    pub item_count: usize,
    /// CI失敗中のPRの数
    pub failure_count: usize,
    pub collapsed: bool,
    pub error: Option<QueryErrorView>,
    /// 畳んでいるときは空
    pub items: Vec<ItemView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct QueryErrorView {
    pub message: String,
    pub cause: QueryErrorCause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum QueryErrorCause {
    /// 取得元ホストの障害。行動できない継続状態のため、目立たせない
    Host,
    /// 検索式の不正など。ユーザーが直すものなので、目立たせる
    Query,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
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
pub enum ItemView {
    PullRequest(PullRequestRow),
    Issue(IssueRow),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct PullRequestRow {
    /// `WorkItem::id`。ジャンプ先・check一覧の開閉・行のキーに使う
    pub id: String,
    pub title: String,
    pub url: String,
    /// "owner/name"
    pub repository: String,
    pub number: i64,
    #[ts(type = "string")]
    pub updated_at: DateTime<Utc>,
    pub is_draft: bool,
    pub ci_glyph: CiGlyph,
    pub labels: LabelsView,
    pub reviewers: ReviewersView,
    /// check一覧と同じ並び(要行動が先)で、0件の状態は含まない
    pub check_summary: Vec<CheckSummarySegment>,
    pub checks: ChecksView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct IssueRow {
    pub id: String,
    pub title: String,
    pub url: String,
    pub repository: String,
    pub number: i64,
    #[ts(type = "string")]
    pub updated_at: DateTime<Utc>,
    pub labels: LabelsView,
}

/// 行頭のCI状態グリフ。失敗だけ灯し、CI未実行は空円で示す
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum CiGlyph {
    Failure,
    Success,
    Pending,
    NotRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LabelsView {
    pub visible: Vec<LabelView>,
    /// 表示しきれなかった数
    pub overflow: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LabelView {
    pub name: String,
    /// GitHubのラベル色("d73a4a" 形式の6桁hex)
    pub color_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ReviewersView {
    pub visible: Vec<ReviewerView>,
    pub overflow: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ReviewerView {
    pub login: String,
    pub avatar_url: Option<String>,
    pub state: ReviewerState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct CheckSummarySegment {
    pub state: CheckState,
    pub count: usize,
}

/// PR行のcheck一覧の状態
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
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
pub enum ChecksView {
    /// checkがない(行をクリックしても展開しない)
    None,
    /// checkがあり、閉じている
    Collapsed,
    Expanded {
        /// 同じ状態が続く範囲ごとの塊
        groups: Vec<CheckGroup>,
        /// 取得上限で切れた分がある場合のGitHubへの入口
        more: Option<MoreChecks>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct CheckGroup {
    pub state: CheckState,
    pub checks: Vec<CheckRowView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct CheckRowView {
    pub name: String,
    /// ジョブの結果ページ。ないcheckは操作に見せない
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct MoreChecks {
    /// 取得できなかったcheckの数
    pub count: usize,
    /// PRのChecksタブ
    pub url: String,
}

impl FeedView {
    pub(super) fn build(ctx: &ViewContext<'_>) -> Self {
        let state = ctx.state;
        let selected = state.effective_selected_channel_id();
        let configs = state.query_configs_in_channel(selected);
        let header = FeedHeader {
            channel: state
                .channels
                .iter()
                .find(|channel| channel.id == selected)
                .map(|channel| ChannelSummary {
                    id: channel.id,
                    name: channel.name.clone(),
                    symbol: channel.symbol_name.clone(),
                }),
            query_count: configs.len(),
            item_count: state.channel_item_count(selected),
            shows_activity_toggle: !ctx.panel.activity_visible,
        };
        let body = if configs.is_empty() {
            FeedBody::Empty {
                reason: if state.channels.is_empty() {
                    FeedEmpty::NoChannels
                } else {
                    FeedEmpty::NoQueries
                },
            }
        } else {
            FeedBody::Groups {
                groups: configs
                    .iter()
                    .map(|config| query_group(ctx, config))
                    .collect(),
            }
        };
        Self {
            header,
            body,
            jump_target: ctx.panel.jump_target.clone(),
        }
    }
}

fn query_group(ctx: &ViewContext<'_>, config: &QueryConfig) -> QueryGroupView {
    let snapshot = ctx.state.snapshot.as_ref();
    let query_snapshot: Option<&QuerySnapshot> =
        snapshot.and_then(|snapshot| snapshot.queries.iter().find(|query| query.id == config.id));
    let items: &[WorkItem] = query_snapshot.map_or(&[], |query| &query.items);
    let host_id = config.host_id.unwrap_or(GitHubHost::DOT_COM_ID);
    let host_label = (host_id != GitHubHost::DOT_COM_ID)
        .then(|| {
            ctx.state
                .hosts
                .iter()
                .find(|host| host.id == host_id)
                .map(|host| host.hostname.clone())
        })
        .flatten();
    let is_host_issue = snapshot.is_some_and(|snapshot| {
        snapshot
            .host_issues
            .iter()
            .any(|issue| issue.host_id == host_id)
    });
    let collapsed = ctx.state.is_query_collapsed(config.id);
    QueryGroupView {
        id: config.id,
        name: config.name.clone(),
        host_label,
        search_query: config.search_query.clone(),
        item_count: items.len(),
        failure_count: items
            .iter()
            .filter(|item| item.pull_request().is_some_and(PullRequest::is_ci_failing))
            .count(),
        collapsed,
        error: query_snapshot
            .and_then(|query| query.error_message.clone())
            .map(|message| QueryErrorView {
                message,
                cause: if is_host_issue {
                    QueryErrorCause::Host
                } else {
                    QueryErrorCause::Query
                },
            }),
        items: if collapsed {
            Vec::new()
        } else {
            items.iter().map(|item| item_view(ctx, item)).collect()
        },
    }
}

fn item_view(ctx: &ViewContext<'_>, item: &WorkItem) -> ItemView {
    match item {
        WorkItem::PullRequest(pr) => ItemView::PullRequest(pull_request_row(ctx, pr)),
        WorkItem::Issue(issue) => ItemView::Issue(issue_row(issue)),
    }
}

fn pull_request_row(ctx: &ViewContext<'_>, pr: &PullRequest) -> PullRequestRow {
    PullRequestRow {
        id: pr.id.clone(),
        title: pr.title.clone(),
        url: pr.url.to_string(),
        repository: pr.repository.clone(),
        number: pr.number,
        updated_at: pr.updated_at,
        is_draft: pr.is_draft,
        ci_glyph: match pr.ci_state {
            CiState::Failure | CiState::Error => CiGlyph::Failure,
            CiState::Success => CiGlyph::Success,
            CiState::Pending | CiState::Expected => CiGlyph::Pending,
            CiState::None => CiGlyph::NotRun,
        },
        labels: labels_view(&pr.labels),
        reviewers: reviewers_view(&pr.reviewers),
        check_summary: check_summary(&pr.checks),
        checks: checks_view(ctx, pr),
    }
}

fn issue_row(issue: &Issue) -> IssueRow {
    IssueRow {
        id: issue.id.clone(),
        title: issue.title.clone(),
        url: issue.url.to_string(),
        repository: issue.repository.clone(),
        number: issue.number,
        updated_at: issue.updated_at,
        labels: labels_view(&issue.labels),
    }
}

fn labels_view(labels: &[LabelTag]) -> LabelsView {
    LabelsView {
        visible: labels
            .iter()
            .take(MAX_LABEL_CHIPS)
            .map(|label| LabelView {
                name: label.name.clone(),
                color_hex: label.color_hex.clone(),
            })
            .collect(),
        overflow: labels.len().saturating_sub(MAX_LABEL_CHIPS),
    }
}

fn reviewers_view(reviewers: &[Reviewer]) -> ReviewersView {
    ReviewersView {
        visible: reviewers
            .iter()
            .take(MAX_REVIEWER_AVATARS)
            .map(|reviewer| ReviewerView {
                login: reviewer.login.clone(),
                avatar_url: reviewer.avatar_url.as_ref().map(ToString::to_string),
                state: reviewer.state,
            })
            .collect(),
        overflow: reviewers.len().saturating_sub(MAX_REVIEWER_AVATARS),
    }
}

/// 要行動順(失敗・保留・キャンセル・成功・スキップ)の状態ごとの件数。0件の状態は含まない
fn check_summary(checks: &[Check]) -> Vec<CheckSummarySegment> {
    [
        CheckState::Failure,
        CheckState::Pending,
        CheckState::Cancelled,
        CheckState::Success,
        CheckState::Skipped,
    ]
    .into_iter()
    .filter_map(|state| {
        let count = checks.iter().filter(|check| check.state == state).count();
        (count > 0).then_some(CheckSummarySegment { state, count })
    })
    .collect()
}

fn checks_view(ctx: &ViewContext<'_>, pr: &PullRequest) -> ChecksView {
    if pr.checks.is_empty() {
        return ChecksView::None;
    }
    if !ctx.panel.is_checks_expanded(&pr.id) {
        return ChecksView::Collapsed;
    }
    // 取得時に要行動順へ整列済みのため、連続する同状態の並び=グループ
    let mut groups: Vec<CheckGroup> = Vec::new();
    for check in &pr.checks {
        let row = CheckRowView {
            name: check.name.clone(),
            url: check.url.as_ref().map(ToString::to_string),
        };
        match groups.last_mut() {
            Some(group) if group.state == check.state => group.checks.push(row),
            _ => groups.push(CheckGroup {
                state: check.state,
                checks: vec![row],
            }),
        }
    }
    let missing = usize::try_from(pr.checks_total_count)
        .unwrap_or(0)
        .saturating_sub(pr.checks.len());
    ChecksView::Expanded {
        groups,
        more: (missing > 0).then(|| MoreChecks {
            count: missing,
            url: checks_tab_url(pr),
        }),
    }
}

/// PRのURLに `checks` を足したもの(Swiftの `appendingPathComponent("checks")`)
fn checks_tab_url(pr: &PullRequest) -> String {
    let mut url = pr.url.clone();
    if let Ok(mut segments) = url.path_segments_mut() {
        segments.pop_if_empty().push("checks");
    }
    url.to_string()
}

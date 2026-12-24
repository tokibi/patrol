//! The feed (`FeedView`). The header of the displayed channels and the list of query groups

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;
use url::Url;

use crate::channels::ChannelConfig;
use crate::hosts::GitHubHost;
use crate::ids::QueryId;
use crate::models::{
    Check, CheckState, CiState, Issue, LabelTag, PullRequest, QueryError, QuerySnapshot, Reviewer,
    ReviewerState, WorkItem,
};
use crate::panel_state::JumpTarget;
use crate::queries::QueryConfig;

use super::activity;
use super::sidebar::ChannelSummary;
use super::ViewContext;

/// The maximum number of label chips to show. Beyond that, only the count is shown
const MAX_LABEL_CHIPS: usize = 4;
/// The maximum number of reviewer avatars to show. Beyond that, only the count is shown
const MAX_REVIEWER_AVATARS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct FeedView {
    pub header: FeedHeader,
    pub body: FeedBody,
    /// The scroll target. When the UI finishes scrolling to the position, it sends `ClearJumpTarget`
    pub jump_target: Option<JumpTarget>,
}

/// The feed column's fixed header
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct FeedHeader {
    /// Which channels the panel shows
    pub scope: FeedScope,
    /// The count shown on the activity's unread tab. It is counted even while the activity is closed
    /// (it is for the header badge while closed, and `ScreenView::Main.activity` is null then)
    pub unread_activity_count: usize,
}

/// What the header names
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
pub enum FeedScope {
    /// There are no channels
    None,
    /// The one displayed channel
    Channel { channel: ChannelSummary },
    /// Two or more channels are displayed
    Channels { count: usize },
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
    /// One displayed channel. The configured order of the queries
    Groups {
        groups: Vec<QueryGroupView>,
    },
    /// Two or more displayed channels. One section per channel, in channel order
    Channels {
        sections: Vec<ChannelSection>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum FeedEmpty {
    /// There are no channels
    NoChannels,
    /// The displayed channel has no queries
    NoQueries,
}

/// The queries of one of several displayed channels
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelSection {
    pub channel: ChannelSummary,
    /// Empty if the channel has no queries
    pub groups: Vec<QueryGroupView>,
}

/// One query's group in the feed
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct QueryGroupView {
    #[ts(type = "string")]
    pub id: QueryId,
    pub name: String,
    /// The host name of a host other than the default (github.com). Used for tooltips and header tags
    pub host_label: Option<String>,
    /// The GitHub search expression. Referenced by the header tooltip
    pub search_query: String,
    /// The GitHub dashboard that lists this search. null when the query's host is no longer in the host list
    pub url: Option<String>,
    /// The number of fetched items (shown even when collapsed)
    pub item_count: usize,
    pub collapsed: bool,
    /// The fetch error. The UI decides the wording
    pub error: Option<QueryError>,
    /// Empty when collapsed
    pub items: Vec<ItemView>,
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
    /// `WorkItem::id`. Used for the jump target, check list expansion and the row key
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
    /// The same order as the check list (needing action first), and states with 0 items are not included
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

/// The CI state glyph at the start of the row. Lights up only for a failure, and shows an empty circle when CI has not run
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
    /// The number that could not be shown
    pub overflow: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LabelView {
    pub name: String,
    /// The GitHub label color (a 6-digit hex in the form "d73a4a")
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

/// The state of the PR row's check list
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
    /// There are no checks (clicking the row does not expand it)
    None,
    /// There are checks, and it is closed
    Collapsed,
    Expanded {
        /// Chunks, one for each run of the same state
        groups: Vec<CheckGroup>,
        /// The entry to GitHub when part of the list was cut at the fetch limit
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
    /// The job result page. A check without one does not look actionable
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct MoreChecks {
    /// The number of checks that could not be fetched
    pub count: usize,
    /// The PR's Checks tab
    pub url: String,
}

impl FeedView {
    pub(super) fn build(ctx: &ViewContext<'_>) -> Self {
        let state = ctx.state;
        let displayed_ids = state.displayed_channel_ids();
        let displayed: Vec<&ChannelConfig> = state
            .channels
            .iter()
            .filter(|channel| displayed_ids.contains(&channel.id))
            .collect();
        let (scope, body) = match displayed.as_slice() {
            [] => (
                FeedScope::None,
                FeedBody::Empty {
                    reason: FeedEmpty::NoChannels,
                },
            ),
            [channel] => (
                FeedScope::Channel {
                    channel: ChannelSummary::from(*channel),
                },
                single_channel_body(ctx, channel),
            ),
            several => (
                FeedScope::Channels {
                    count: several.len(),
                },
                FeedBody::Channels {
                    sections: several
                        .iter()
                        .map(|channel| ChannelSection {
                            channel: ChannelSummary::from(*channel),
                            groups: query_groups(ctx, channel),
                        })
                        .collect(),
                },
            ),
        };
        Self {
            header: FeedHeader {
                scope,
                unread_activity_count: activity::rows(ctx, false).len(),
            },
            body,
            jump_target: ctx.panel.jump_target.clone(),
        }
    }
}

fn single_channel_body(ctx: &ViewContext<'_>, channel: &ChannelConfig) -> FeedBody {
    let groups = query_groups(ctx, channel);
    if groups.is_empty() {
        FeedBody::Empty {
            reason: FeedEmpty::NoQueries,
        }
    } else {
        FeedBody::Groups { groups }
    }
}

/// The groups of the channel's queries, in the configured order
fn query_groups(ctx: &ViewContext<'_>, channel: &ChannelConfig) -> Vec<QueryGroupView> {
    ctx.state
        .query_configs_in_channel(channel.id)
        .iter()
        .map(|config| query_group(ctx, config))
        .collect()
}

fn query_group(ctx: &ViewContext<'_>, config: &QueryConfig) -> QueryGroupView {
    let snapshot = ctx.state.snapshot.as_ref();
    let query_snapshot: Option<&QuerySnapshot> =
        snapshot.and_then(|snapshot| snapshot.queries.iter().find(|query| query.id == config.id));
    let items: &[WorkItem] = query_snapshot.map_or(&[], |query| &query.items);
    let host_id = config.host_id.unwrap_or(GitHubHost::DOT_COM_ID);
    let host = ctx.state.hosts.iter().find(|host| host.id == host_id);
    let host_label = host
        .filter(|host| host.id != GitHubHost::DOT_COM_ID)
        .map(|host| host.hostname.clone());
    let collapsed = ctx.state.is_query_collapsed(config.id);
    QueryGroupView {
        id: config.id,
        name: config.name.clone(),
        host_label,
        search_query: config.search_query.clone(),
        url: host.and_then(|host| dashboard_url(host, &config.search_query)),
        item_count: items.len(),
        collapsed,
        error: query_snapshot.and_then(|query| query.error.clone()),
        items: if collapsed {
            Vec::new()
        } else {
            items.iter().map(|item| item_view(ctx, item)).collect()
        },
    }
}

/// The dashboard that shows the results of a search across repositories.
/// Only a search limited to pull requests goes to `/pulls`. `/issues` also takes a search for both kinds
fn dashboard_url(host: &GitHubHost, search_query: &str) -> Option<String> {
    let only_pull_requests = search_query.split_whitespace().any(|term| {
        ["is:pr", "type:pr"]
            .iter()
            .any(|pr| term.eq_ignore_ascii_case(pr))
    });
    let path = if only_pull_requests {
        "pulls"
    } else {
        "issues"
    };
    let mut url = Url::parse(&format!("https://{}/{path}", host.hostname)).ok()?;
    url.query_pairs_mut().append_pair("q", search_query);
    Some(url.into())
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

/// The count for each state, in order of needing action (failure, pending, cancelled, success, skipped). States with 0 items are not included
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
    // The checks were already sorted by needing action when fetched, so a run of the same state = a group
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

/// The PR's URL with `checks` added (Swift's `appendingPathComponent("checks")`)
fn checks_tab_url(pr: &PullRequest) -> String {
    let mut url = pr.url.clone();
    if let Ok(mut segments) = url.path_segments_mut() {
        segments.pop_if_empty().push("checks");
    }
    url.to_string()
}

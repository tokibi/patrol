//! The sidebar (`SidebarView`). A tree with channels at the top level, and the entry to settings

use std::collections::HashSet;

use serde::Serialize;
use ts_rs::TS;

use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, QueryId};
use crate::models::{HostErrorKind, QuerySnapshot, WorkItem};
use crate::panel_state::Screen;
use crate::queries::QueryConfig;
use crate::sidebar_tree::{channel_groups, SidebarGroup};

use super::ViewContext;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SidebarView {
    /// The channel for the display scope. null if there are no channels (used to match a menu bar click)
    #[ts(type = "string | null")]
    pub selected_channel_id: Option<ChannelId>,
    /// Whether a query can be added (true if the overall limit `QueryConfig::MAX_QUERIES` has not been reached)
    pub can_add_query: bool,
    /// Whether the settings screen is shown (the selected state of the "Settings" row)
    pub settings_selected: bool,
    /// The channel order. If a query refers to a deleted channel, an unaffiliated group is added at the end
    pub groups: Vec<SidebarGroupView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SidebarGroupView {
    pub group: SidebarGroup,
    /// null for the unaffiliated group
    pub channel: Option<ChannelSummary>,
    /// Whether it is the selected channel's group. The query rows under it also share one light or dark shade across the whole group
    pub selected: bool,
    /// Whether the query rows under it are collapsed
    pub collapsed: bool,
    /// The number of items under the group (shown at the right end of the row while collapsed. For a channel it is the unique count)
    pub item_count: usize,
    pub queries: Vec<SidebarQueryView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelSummary {
    #[ts(type = "string")]
    pub id: ChannelId,
    pub name: String,
    /// An SF Symbol name
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SidebarQueryView {
    #[ts(type = "string")]
    pub id: QueryId,
    pub name: String,
    /// The number of fetched items (shown at the right end of the row. Not shown if 0)
    pub count: usize,
    /// A note on an outage of the host it fetches from. If present, a subdued icon is shown
    pub host_issue: Option<HostErrorKind>,
}

impl SidebarView {
    pub(super) fn build(ctx: &ViewContext<'_>) -> Self {
        let state = ctx.state;
        let selected = state.effective_selected_channel_id();
        let groups = channel_groups(&state.channels, &state.configs)
            .into_iter()
            .map(|group| {
                let key = group.group();
                let queries: Vec<SidebarQueryView> = group
                    .configs
                    .iter()
                    .map(|config| SidebarQueryView {
                        id: config.id,
                        name: config.name.clone(),
                        count: query_item_count(ctx, config),
                        host_issue: host_issue(ctx, config),
                    })
                    .collect();
                let item_count = unique_item_count(ctx, &group.configs);
                SidebarGroupView {
                    group: key,
                    selected: group.channel.is_some_and(|channel| channel.id == selected),
                    collapsed: ctx.panel.is_group_collapsed(key),
                    item_count,
                    channel: group.channel.map(|channel| ChannelSummary {
                        id: channel.id,
                        name: channel.name.clone(),
                        symbol: channel.symbol_name.clone(),
                    }),
                    queries,
                }
            })
            .collect();
        Self {
            selected_channel_id: (!state.channels.is_empty()).then_some(selected),
            can_add_query: state.configs.len() < QueryConfig::MAX_QUERIES,
            settings_selected: matches!(ctx.panel.screen, Screen::Settings { .. }),
            groups,
        }
    }
}

/// A query's fetch result. None for a query when no snapshot has been fetched, or when the query has not been fetched yet
fn query_snapshot<'a>(ctx: &'a ViewContext<'_>, config: &QueryConfig) -> Option<&'a QuerySnapshot> {
    ctx.state
        .snapshot
        .as_ref()?
        .queries
        .iter()
        .find(|query| query.id == config.id)
}

fn query_item_count(ctx: &ViewContext<'_>, config: &QueryConfig) -> usize {
    query_snapshot(ctx, config).map_or(0, |query| query.items.len())
}

/// The number of unique items across queries. An item that matches several queries counts as one
/// (it counts the same way as the channel badge `AppState::channel_item_count`, and is also used for the unaffiliated group)
fn unique_item_count(ctx: &ViewContext<'_>, configs: &[QueryConfig]) -> usize {
    configs
        .iter()
        .filter_map(|config| query_snapshot(ctx, config))
        .flat_map(|query| query.items.iter().map(WorkItem::id))
        .collect::<HashSet<&str>>()
        .len()
}

/// The note about an outage if the query's host (github.com when unset) has one
fn host_issue(ctx: &ViewContext<'_>, config: &QueryConfig) -> Option<HostErrorKind> {
    let host_id = config.host_id.unwrap_or(GitHubHost::DOT_COM_ID);
    ctx.state
        .snapshot
        .as_ref()?
        .host_issues
        .iter()
        .find(|issue| issue.host_id == host_id)
        .map(|issue| issue.kind)
}

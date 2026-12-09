//! サイドバー(`SidebarView`)。チャンネルを最上位とするツリーと、設定への入口

use serde::Serialize;
use ts_rs::TS;

use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, QueryId};
use crate::models::PullRequest;
use crate::panel_state::Screen;
use crate::queries::QueryConfig;
use crate::sidebar_tree::{channel_groups, SidebarGroup};

use super::ViewContext;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SidebarView {
    /// 表示スコープのチャンネル。チャンネルが1つもなければnull(メニューバーのクリックの照合に使う)
    #[ts(type = "string | null")]
    pub selected_channel_id: Option<ChannelId>,
    /// クエリを追加できるか(全体の上限 `QueryConfig::MAX_QUERIES` に達していなければ真)
    pub can_add_query: bool,
    /// 設定画面を表示中か(「設定」行の選択表示)
    pub settings_selected: bool,
    /// チャンネルの順。削除済みチャンネルを参照するクエリがあれば、末尾に未所属グループが付く
    pub groups: Vec<SidebarGroupView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SidebarGroupView {
    pub group: SidebarGroup,
    /// 未所属グループはnull
    pub channel: Option<ChannelSummary>,
    /// 選択中のチャンネルのグループか。配下のクエリ行も、グループ全体で明暗を揃える
    pub selected: bool,
    /// 配下のクエリ行を畳んでいるか
    pub collapsed: bool,
    /// グループ配下のアイテム件数(畳んでいるときに行の右端へ出す。チャンネルはユニーク件数)
    pub item_count: usize,
    /// 配下のクエリにCI失敗中のPRが含まれるか
    pub has_failure: bool,
    pub queries: Vec<SidebarQueryView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelSummary {
    #[ts(type = "string")]
    pub id: ChannelId,
    pub name: String,
    /// SF Symbolの名前
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SidebarQueryView {
    #[ts(type = "string")]
    pub id: QueryId,
    pub name: String,
    /// 取得済みのアイテム数(行の右端に出す。0なら出さない)
    pub count: usize,
    /// CI失敗中のPRを含むか
    pub has_failure: bool,
    /// 取得元ホストの障害の注記。あれば控えめなアイコンを出す
    pub host_issue_message: Option<String>,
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
                        has_failure: query_has_failure(ctx, config),
                        host_issue_message: host_issue_message(ctx, config),
                    })
                    .collect();
                let item_count = group.channel.map_or_else(
                    || queries.iter().map(|query| query.count).sum(),
                    |channel| state.channel_item_count(channel.id),
                );
                let has_failure = queries.iter().any(|query| query.has_failure);
                SidebarGroupView {
                    group: key,
                    selected: group.channel.is_some_and(|channel| channel.id == selected),
                    collapsed: ctx.panel.is_group_collapsed(key),
                    item_count,
                    has_failure,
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

fn query_item_count(ctx: &ViewContext<'_>, config: &QueryConfig) -> usize {
    ctx.state.snapshot.as_ref().map_or(0, |snapshot| {
        snapshot
            .queries
            .iter()
            .find(|query| query.id == config.id)
            .map_or(0, |query| query.items.len())
    })
}

fn query_has_failure(ctx: &ViewContext<'_>, config: &QueryConfig) -> bool {
    ctx.state.snapshot.as_ref().is_some_and(|snapshot| {
        snapshot
            .queries
            .iter()
            .find(|query| query.id == config.id)
            .is_some_and(|query| {
                query
                    .items
                    .iter()
                    .any(|item| item.pull_request().is_some_and(PullRequest::is_ci_failing))
            })
    })
}

/// クエリの取得元ホスト(未設定ならgithub.com)に障害があれば、その注記
pub(super) fn host_issue_message(ctx: &ViewContext<'_>, config: &QueryConfig) -> Option<String> {
    let host_id = config.host_id.unwrap_or(GitHubHost::DOT_COM_ID);
    ctx.state
        .snapshot
        .as_ref()?
        .host_issues
        .iter()
        .find(|issue| issue.host_id == host_id)
        .map(|issue| issue.message.clone())
}

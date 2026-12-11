//! The dialog (`DialogView`). The query editor, the channel editor, and the confirmation and failure notice for importing a settings file

use serde::Serialize;
use ts_rs::TS;

use crate::dialog::{
    ChannelEditorSession, DeleteStage, Dialog, EditorMode, Notice, QueryEditorSession,
    SYMBOL_PALETTE,
};
use crate::hosts::GitHubHost;
use crate::ids::{ChannelId, HostId, QueryId};
use crate::query_form::{Involvement, Kind};
use crate::settings_file::SettingsFileError;

use super::ViewContext;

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
pub enum DialogView {
    QueryEditor(QueryEditorView),
    ChannelEditor(ChannelEditorView),
    ImportConfirm(ImportConfirmView),
    /// `NoticeView` also represents its kind with `type`, so its content goes into fields (so the same keys do not collide)
    Notice {
        notice: NoticeView,
    },
}

// MARK: - Query editor

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct QueryEditorView {
    #[ts(type = "string")]
    pub query_id: QueryId,
    pub name: String,
    /// The choices for the host to fetch from. null when github.com is the only host, since there is nothing to choose
    pub hosts: Option<Vec<HostOption>>,
    /// The selected host (`HostOption::value`). null is github.com
    #[ts(type = "string | null")]
    pub host_id: Option<HostId>,
    pub channels: Vec<ChannelOption>,
    #[ts(type = "string")]
    pub channel_id: ChannelId,
    pub condition: ConditionView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct HostOption {
    /// The value passed to `host` of `EditQuery`. github.com is null (the query's `hostID` is unset)
    #[ts(type = "string | null")]
    pub value: Option<HostId>,
    pub hostname: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelOption {
    #[ts(type = "string")]
    pub id: ChannelId,
    pub name: String,
}

/// The condition editing area. Either the form or a directly written search expression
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
pub enum ConditionView {
    Form {
        kind: Kind,
        /// The target. null means not specified
        involvement: Option<Involvement>,
        /// Comma-separated input text
        include_labels_text: String,
        exclude_labels_text: String,
        repo: String,
        /// The search expression built from the form (a read-only product)
        search_query: String,
    },
    Raw {
        search_query: String,
        /// The search expression could not be parsed when trying to switch to the form
        form_unavailable_hint: bool,
    },
}

// MARK: - Channel editor

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ChannelEditorView {
    #[ts(type = "string")]
    pub channel_id: ChannelId,
    pub name: String,
    pub symbol: String,
    /// The icon choices (SF Symbol names)
    pub symbol_palette: Vec<String>,
    pub shows_in_menu_bar: bool,
    pub notify_on_new_match: bool,
    pub notify_on_ci_change: bool,
    pub notify_on_review_decision: bool,
    pub notify_on_new_comment: bool,
    /// The number of queries that belong to this channel
    pub member_count: usize,
    pub delete: ChannelDeleteView,
}

/// The delete stage. To avoid leaving queries with no channel, a channel with queries cannot be deleted until a destination is chosen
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
pub enum ChannelDeleteView {
    /// It has no queries. Sends `DeleteChannel` after a two-step click (a channel with 0 queries can also be deleted)
    Direct,
    /// It has queries. "Delete..." moves on to choosing the destination
    NeedsDestination {
        /// Whether there is another channel that can be the destination. If not, it cannot be deleted
        can_begin: bool,
    },
    ChoosingDestination {
        destinations: Vec<ChannelOption>,
        #[ts(type = "string | null")]
        selected: Option<ChannelId>,
        /// The destination has been chosen (the "Move and Delete" button can be pressed)
        can_confirm: bool,
    },
}

// MARK: - Confirmation and failure notice for importing a settings file

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ImportConfirmView {
    /// The number of channels in the file (they replace the current ones)
    pub channel_count: usize,
    pub query_count: usize,
    /// The unregistered hostnames that will be added
    pub added_hostnames: Vec<String>,
}

/// A failure to write or read the settings file. The UI decides the wording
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
pub enum NoticeView {
    ExportFailed { error: SettingsFileError },
    FileWriteFailed { message: String },
    FileReadFailed { message: String },
    ImportInvalid { error: SettingsFileError },
}

impl From<&Notice> for NoticeView {
    fn from(notice: &Notice) -> Self {
        match notice.clone() {
            Notice::ExportFailed { error } => Self::ExportFailed { error },
            Notice::FileWriteFailed { message } => Self::FileWriteFailed { message },
            Notice::FileReadFailed { message } => Self::FileReadFailed { message },
            Notice::ImportInvalid { error } => Self::ImportInvalid { error },
        }
    }
}

impl DialogView {
    /// `None` when the target of the open dialog is not found (no dialog is shown)
    pub(super) fn build(ctx: &ViewContext<'_>, dialog: &Dialog) -> Option<Self> {
        Some(match dialog {
            Dialog::QueryEditor(session) => Self::QueryEditor(query_editor(ctx, session)),
            Dialog::ChannelEditor(session) => Self::ChannelEditor(channel_editor(ctx, session)?),
            Dialog::ImportConfirm(imported) => Self::ImportConfirm(ImportConfirmView {
                channel_count: imported.channels.len(),
                query_count: imported.queries.len(),
                added_hostnames: imported
                    .added_hosts
                    .iter()
                    .map(|host| host.hostname.clone())
                    .collect(),
            }),
            Dialog::Notice(notice) => Self::Notice {
                notice: notice.into(),
            },
        })
    }
}

fn query_editor(ctx: &ViewContext<'_>, session: &QueryEditorSession) -> QueryEditorView {
    let query = &session.query;
    let hosts = &ctx.state.hosts;
    QueryEditorView {
        query_id: query.id,
        name: query.name.clone(),
        hosts: (hosts.len() > 1).then(|| {
            hosts
                .iter()
                .map(|host| HostOption {
                    value: (host.id != GitHubHost::DOT_COM_ID).then_some(host.id),
                    hostname: host.hostname.clone(),
                })
                .collect()
        }),
        host_id: query.host_id,
        channels: channel_options(ctx, None),
        channel_id: query.channel_id,
        condition: match session.mode {
            EditorMode::Form => ConditionView::Form {
                kind: session.form.kind,
                involvement: session.form.involvement,
                include_labels_text: session.include_labels_text.clone(),
                exclude_labels_text: session.exclude_labels_text.clone(),
                repo: session.form.repo.clone(),
                search_query: query.search_query.clone(),
            },
            EditorMode::Raw => ConditionView::Raw {
                search_query: query.search_query.clone(),
                form_unavailable_hint: session.shows_form_unavailable_hint,
            },
        },
    }
}

fn channel_options(ctx: &ViewContext<'_>, except: Option<ChannelId>) -> Vec<ChannelOption> {
    ctx.state
        .channels
        .iter()
        .filter(|channel| Some(channel.id) != except)
        .map(|channel| ChannelOption {
            id: channel.id,
            name: channel.name.clone(),
        })
        .collect()
}

fn channel_editor(
    ctx: &ViewContext<'_>,
    session: &ChannelEditorSession,
) -> Option<ChannelEditorView> {
    let channel = ctx
        .state
        .channels
        .iter()
        .find(|channel| channel.id == session.channel_id)?;
    let member_count = ctx
        .state
        .configs
        .iter()
        .filter(|config| config.channel_id == channel.id)
        .count();
    let destinations = channel_options(ctx, Some(channel.id));
    let delete = match session.delete {
        DeleteStage::ChoosingDestination { destination } => {
            ChannelDeleteView::ChoosingDestination {
                destinations,
                selected: destination,
                can_confirm: destination.is_some(),
            }
        }
        DeleteStage::Idle if member_count == 0 => ChannelDeleteView::Direct,
        DeleteStage::Idle => ChannelDeleteView::NeedsDestination {
            can_begin: !destinations.is_empty(),
        },
    };
    Some(ChannelEditorView {
        channel_id: channel.id,
        name: channel.name.clone(),
        symbol: channel.symbol_name.clone(),
        symbol_palette: SYMBOL_PALETTE
            .iter()
            .map(|symbol| (*symbol).to_owned())
            .collect(),
        shows_in_menu_bar: channel.shows_in_menu_bar,
        notify_on_new_match: channel.notify_on_new_match,
        notify_on_ci_change: channel.notify_on_ci_change,
        notify_on_review_decision: channel.notify_on_review_decision,
        notify_on_new_comment: channel.notify_on_new_comment,
        member_count,
        delete,
    })
}

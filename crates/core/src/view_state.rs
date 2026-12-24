//! Everything the UI renders (`ViewState`). The types are split by panel area, and each area's type and the code that builds it
//! live in the same file. The UI decides the wording, colors, layout and relative-time formatting. This module holds only what to show and in what order.

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::app_state::{AppState, AppStatus};
use crate::locale::{Language, Locale};
use crate::panel_state::{PanelState, Screen};
use crate::shell_settings::{ShellSettings, WindowStyle};

mod activity;
mod dialog;
mod feed;
mod settings;
mod sidebar;

pub use activity::{
    ActivityDayGroup, ActivityDetail, ActivityKind, ActivityRow, ActivityView, DayBucket, Weekday,
};
pub use dialog::{
    ChannelDeleteView, ChannelEditorView, ChannelOption, ConditionView, DialogView, HostOption,
    ImportConfirmView, NoticeView, QueryEditorView,
};
pub use feed::{
    ChannelSection, CheckGroup, CheckRowView, CheckSummarySegment, ChecksView, CiGlyph, FeedBody,
    FeedEmpty, FeedHeader, FeedScope, FeedView, IssueRow, ItemView, LabelView, LabelsView,
    MoreChecks, PullRequestRow, QueryGroupView, ReviewerView, ReviewersView,
};
pub use settings::{
    normalized_hostname, AddHostView, HostView, SettingsView, SettingsYamlView, ShortcutView,
    POLL_INTERVAL_CHOICES,
};
pub use sidebar::{ChannelSummary, SidebarGroupView, SidebarQueryView, SidebarView};

/// The input for building. The time and time zone are passed in from outside (the `Core`'s clock and offset)
pub(crate) struct ViewContext<'a> {
    pub state: &'a AppState,
    pub panel: &'a PanelState,
    pub shell_settings: &'a ShellSettings,
    pub locale: Locale,
    pub language: Language,
    pub now: DateTime<Utc>,
    pub offset: FixedOffset,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ViewState {
    /// The display language. The UI chooses the wording with it
    pub locale: Locale,
    pub status: StatusView,
    /// The time of the last successful fetch. null if none has succeeded yet
    #[ts(type = "string | null")]
    pub last_updated: Option<DateTime<Utc>>,
    pub layout: LayoutView,
    pub sidebar: SidebarView,
    /// The screen shown across the whole right side. A dialog overlays the screen
    pub screen: ScreenView,
    pub dialog: Option<DialogView>,
}

/// One state sent to the UI. The shell assigns `revision` while holding the core's lock (the core does not interpret the value).
/// When several threads send `ViewState`, an old state can arrive after a new one,
/// so the UI discards updates older than the version it holds. The `view_state` response belongs to the same number sequence
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ViewStateUpdate {
    /// A number that increases in the order of state changes. Starts at 1
    #[ts(type = "number")]
    pub revision: u64,
    pub view: ViewState,
}

/// The core has already clamped the widths to their allowed range
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LayoutView {
    pub sidebar_width: f64,
    pub activity_width: f64,
    pub activity_visible: bool,
    pub frame: FrameView,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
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
pub enum FrameView {
    /// The floating style. The core decides the width, and the shell sizes the window to `panel_width`
    Floating {
        feed_width: f64,
        /// The overall panel width (the sum of the pane widths and the chrome band). It grows and shrinks as the activity opens and closes
        panel_width: f64,
    },
    /// The standard style, a regular window. The user sizes it and the feed takes the width left over. The shell keeps the window at least `min_width` wide
    Standard { min_width: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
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
pub enum ScreenView {
    /// The monitoring screen. The feed (with the channel header) and, when shown, the activity
    Main {
        feed: FeedView,
        activity: Option<ActivityView>,
    },
    Settings {
        settings: SettingsView,
    },
}

/// The kind of fetch status. The UI decides the wording
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StatusView {
    SettingUp,
    Ok,
    NetworkError,
    AuthError,
    RateLimited {
        /// The expected time of resumption. null if unknown
        #[ts(type = "string | null")]
        until: Option<DateTime<Utc>>,
    },
}

impl From<&AppStatus> for StatusView {
    fn from(status: &AppStatus) -> Self {
        match status {
            AppStatus::SettingUp => Self::SettingUp,
            AppStatus::Ok => Self::Ok,
            AppStatus::NetworkError => Self::NetworkError,
            AppStatus::AuthError => Self::AuthError,
            AppStatus::RateLimited { until } => Self::RateLimited { until: *until },
        }
    }
}

impl ViewState {
    pub(crate) fn build(ctx: &ViewContext<'_>) -> Self {
        let panel = ctx.panel;
        let screen = match &panel.screen {
            Screen::Main => ScreenView::Main {
                feed: FeedView::build(ctx),
                activity: panel.activity_visible.then(|| ActivityView::build(ctx)),
            },
            Screen::Settings {
                add_host,
                recording_shortcut,
                yaml_draft,
            } => ScreenView::Settings {
                settings: SettingsView::build(
                    ctx,
                    add_host.as_deref(),
                    *recording_shortcut,
                    yaml_draft.as_ref(),
                ),
            },
        };
        Self {
            locale: ctx.locale,
            status: (&ctx.state.status).into(),
            last_updated: ctx.state.last_updated,
            layout: LayoutView {
                sidebar_width: panel.widths.sidebar,
                activity_width: panel.widths.activity,
                activity_visible: panel.activity_visible,
                frame: match ctx.shell_settings.window_style {
                    WindowStyle::Floating => FrameView::Floating {
                        feed_width: panel.widths.feed,
                        panel_width: panel.panel_width(),
                    },
                    WindowStyle::Standard => FrameView::Standard {
                        min_width: panel.min_width(),
                    },
                },
            },
            sidebar: SidebarView::build(ctx),
            screen,
            dialog: panel
                .dialog
                .as_ref()
                .and_then(|dialog| DialogView::build(ctx, dialog)),
        }
    }
}

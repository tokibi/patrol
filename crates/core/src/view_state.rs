//! UIが描画するすべて(`ViewState`)。パネルの領域ごとに型を分け、各領域の型と、それを組み立てる処理を
//! 同じファイルに置く。文言・色・レイアウト・相対時刻の整形はUIが決め、ここは何をどの順で出すかだけを持つ。

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::app_state::{AppState, AppStatus};
use crate::locale::{Language, Locale};
use crate::panel_state::{PanelState, Screen};
use crate::shell_settings::ShellSettings;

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
    CheckGroup, CheckRowView, CheckSummarySegment, ChecksView, CiGlyph, FeedBody, FeedEmpty,
    FeedHeader, FeedView, IssueRow, ItemView, LabelView, LabelsView, MoreChecks, PullRequestRow,
    QueryGroupView, ReviewerView, ReviewersView,
};
pub use settings::{
    normalized_hostname, AddHostView, HostView, SettingsView, ShortcutView, POLL_INTERVAL_CHOICES,
};
pub use sidebar::{ChannelSummary, SidebarGroupView, SidebarQueryView, SidebarView};

/// 組み立てに使う入力。時刻とタイムゾーンは外から渡される(`Core` の時計とオフセット)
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
    /// 画面の言語。UIはこれで文言を選ぶ
    pub locale: Locale,
    pub status: StatusView,
    /// 最後に取得へ成功した時刻。まだ成功していなければnull
    #[ts(type = "string | null")]
    pub last_updated: Option<DateTime<Utc>>,
    pub layout: LayoutView,
    pub sidebar: SidebarView,
    /// 右側全域に出す画面。ダイアログは画面の上に重なる
    pub screen: ScreenView,
    pub dialog: Option<DialogView>,
}

/// UIへ流す1回分の状態。`revision` はシェルが、コアのロックを持ったまま採番する(コアは値を解釈しない)。
/// 複数のスレッドが `ViewState` を流すと、古い状態が新しい状態の後に届くことがあるため、
/// UIは持っている版より古い更新を捨てる。`view_state` の応答も同じ番号の列に属する
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ViewStateUpdate {
    /// 状態の変更の順に増える番号。1から始まる
    #[ts(type = "number")]
    pub revision: u64,
    pub view: ViewState,
}

/// ペインの幅と、そこから導出するパネル全体の幅。幅の許容範囲への収めはコアが済ませている
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LayoutView {
    pub sidebar_width: f64,
    pub feed_width: f64,
    pub activity_width: f64,
    pub activity_visible: bool,
    /// パネル全体の幅(ペイン幅の合計とchrome帯)。アクティビティの開閉で増減する
    pub panel_width: f64,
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
    /// 監視画面。フィード(チャンネル見出しつき)と、表示中ならアクティビティ
    Main {
        feed: FeedView,
        activity: Option<ActivityView>,
    },
    Settings {
        settings: SettingsView,
    },
}

/// 取得状態の種類。文言はUIが決める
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
        /// 再開の見込み時刻。不明ならnull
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
            } => ScreenView::Settings {
                settings: SettingsView::build(ctx, add_host.as_deref(), *recording_shortcut),
            },
        };
        Self {
            locale: ctx.locale,
            status: (&ctx.state.status).into(),
            last_updated: ctx.state.last_updated,
            layout: LayoutView {
                sidebar_width: panel.widths.sidebar,
                feed_width: panel.widths.feed,
                activity_width: panel.widths.activity,
                activity_visible: panel.activity_visible,
                panel_width: panel.panel_width(),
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

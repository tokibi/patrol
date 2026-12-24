use serde::Deserialize;
use ts_rs::TS;

use crate::dialog::QueryEdit;
use crate::ids::{ChannelId, HostId, QueryId, TimelineEventId};
use crate::layout::PaneHandle;
use crate::locale::Language;
use crate::panel_state::ActivityTab;
use crate::shell_settings::{Shortcut, WindowStyle};
use crate::shortcut_keys::ModifierKeys;
use crate::sidebar_tree::{QueryDropTarget, SidebarGroup};

/// All user operations. The UI only passes them to the core, and the core decides the result.
/// Operations inside a dialog (such as `EditQuery`) apply to the open dialog,
/// and do nothing if no matching dialog is open
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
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
pub enum Action {
    // MARK: Sidebar
    /// Click on a channel row. Shows only that channel. An unknown id shows the first channel
    SelectChannel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// Click on the checkbox of a channel row. Adds the channel to the displayed ones, or removes it.
    /// The only displayed channel stays, and an unknown id does nothing
    ToggleChannel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// Chevron on a channel row. Toggles the query rows under it (persisted)
    ToggleSidebarGroup {
        group: SidebarGroup,
    },
    /// Click on a query row. Returns to the main view, shows only the query's channel if it is not displayed, and jumps to the matching group in the feed
    JumpToQuery {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    /// The UI has finished the jump scroll
    ClearJumpTarget,
    /// Drag of a query row. The UI decides the drop target from coordinates and passes it
    MoveQuery {
        #[ts(type = "string")]
        query_id: QueryId,
        target: QueryDropTarget,
    },
    /// Drag of a channel row (group). `after` is true when the pointer is in the lower half of the drop target group
    MoveChannel {
        #[ts(type = "string")]
        channel_id: ChannelId,
        target: SidebarGroup,
        after: bool,
    },
    /// The "+" in the header. Creates a channel and opens the settings dialog. `name` is the name of the new channel (the UI chooses the text for the language)
    AddChannel {
        name: String,
    },
    /// The "+" on a channel row. Creates a query in that channel and opens the editor
    AddQuery {
        #[ts(type = "string")]
        channel_id: ChannelId,
        /// The name of the new query (the UI chooses the text for the language)
        name: String,
    },
    /// Sync now
    RefreshNow,
    /// Quits the app. This is ⌘Q while the panel is in front (the invisible button in the Swift `PanelView`)
    Quit,
    /// Esc when nothing in front takes it (no dialog, field or settings screen). The floating panel closes, and a standard window stays
    Dismiss,

    // MARK: Feed
    /// Click on a query header. Toggles the query group (persisted)
    ToggleQueryCollapsed {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    /// Click on a PR row. Toggles the check list (this session only). `pr_id` is `PullRequestRow::id`
    ToggleChecks {
        pr_id: String,
    },

    // MARK: Activity
    SetActivityTab {
        tab: ActivityTab,
    },
    /// Archives all unread activity of the displayed channels at once
    ArchiveTimeline,
    /// Archives one row of the displayed channels' activity. `id` is the row id (`ActivityRow::id`)
    ArchiveTimelineEntry {
        #[ts(type = "string")]
        id: TimelineEventId,
    },
    /// The activity toggle button (persisted)
    ToggleActivity,

    // MARK: Pane width
    /// During a drag of a pane border or the window edge. `dx` is the cumulative movement since the drag started (positive to the right)
    DragPane {
        handle: PaneHandle,
        dx: f64,
    },
    /// The drag is committed. Persists the pane widths
    EndPaneDrag,

    // MARK: Dialog
    OpenQueryEditor {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    OpenChannelEditor {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// Closes the dialog (background click, close button, "完了", or cancel).
    /// Closing the query editor refetches, to apply changes to the search expression
    CloseDialog,
    EditQuery {
        edit: QueryEdit,
    },
    /// Deletes the query in the open query editor and closes it (the two-step confirmation is in the UI)
    DeleteQuery,
    EditChannel {
        edit: ChannelEdit,
    },
    /// First step of deleting a channel. Moves on to the step where the user picks a destination for its queries
    BeginChannelDelete,
    /// Choice of the destination. `null` means "選択してください"
    ChooseDeleteDestination {
        #[ts(type = "string | null")]
        channel_id: Option<ChannelId>,
    },
    CancelChannelDelete,
    /// Deletes the channel in the open channel editor and closes it.
    /// If the channel has queries, moves them to the chosen destination first, then deletes (does nothing if there is no destination)
    DeleteChannel,

    // MARK: Settings
    OpenSettings,
    CloseSettings,
    /// The "設定" row at the bottom of the sidebar. Closes the settings if they are open
    ToggleSettings,
    SetLaunchAtLogin {
        enabled: bool,
    },
    /// The shell reports the real login item state (at startup, and after `SetLaunchAtLogin` fails)
    SyncLaunchAtLogin {
        enabled: bool,
    },
    /// Choice of language in the settings. Persists it and makes the shell change the language of native menus
    SetLanguage {
        language: Language,
    },
    SetWindowStyle {
        style: WindowStyle,
    },
    SetShortcut {
        shortcut: Option<Shortcut>,
    },
    /// Click on the shortcut field. Starts recording key input
    StartRecordingShortcut,
    /// Stops recording (the field lost focus). Leaves the current setting unchanged
    StopRecordingShortcut,
    /// A key pressed while recording. `code` is `KeyboardEvent.code`. The core decides which of these applies: register the shortcut, cancel (Esc),
    /// clear (Delete), or ignore (for example, no modifier key)
    RecordShortcutKey {
        code: String,
        modifiers: ModifierKeys,
    },
    /// "ホストを追加". Opens the input field
    StartAddingHost,
    /// Change of the input field text
    EditNewHostname {
        text: String,
    },
    CancelAddingHost,
    /// Adds the host name in the input field. Does nothing if it is invalid or a duplicate
    AddHost,
    RemoveHost {
        #[ts(type = "string")]
        host_id: HostId,
    },
    SetHostPollInterval {
        #[ts(type = "string")]
        host_id: HostId,
        seconds: f64,
    },
    ExportSettings,
    /// Has the shell choose a file, whose content comes back as `SettingsFileRead`
    ImportSettings,
    /// A change in the YAML editor. Ignored outside the settings screen.
    /// Text equal to the current settings' YAML is not an edit, so the editor shows the current settings again
    EditSettingsYaml {
        text: String,
    },
    /// Discards the edit in the YAML editor. Ignored outside the settings screen
    RevertSettingsYaml,
    /// If the edit in the YAML editor passes validation, the confirmation dialog opens,
    /// and if not, the editor shows why. Ignored unless there is an edit
    ApplySettingsYaml,
    /// The shell passes the content of the chosen settings file. Settings opens if it is not open, the text replaces any edit,
    /// and it is applied. If it passes validation, the confirmation dialog opens. If not, the text stays in the editor with the reason
    SettingsFileRead {
        text: String,
    },
    /// The shell reports a failure to read or write a file
    SettingsFileFailed {
        failure: FileFailure,
        message: String,
    },
    /// "置き換える" in the confirmation dialog
    ConfirmImport,
}

/// An edit to the channel editor. The value is applied to the store at once, and also to the menu bar and sidebar
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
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
pub enum ChannelEdit {
    Name {
        name: String,
    },
    /// Icon. Symbols not in the palette are ignored
    Symbol {
        symbol: String,
    },
    ShowsInMenuBar {
        enabled: bool,
    },
    NotifyOnNewMatch {
        enabled: bool,
    },
    NotifyOnCiChange {
        enabled: bool,
    },
    NotifyOnReviewDecision {
        enabled: bool,
    },
    NotifyOnNewComment {
        enabled: bool,
    },
}

/// The one that failed, of reading and writing the file
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum FileFailure {
    Write,
    Read,
}

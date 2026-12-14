//! The panel's UI state (the `@State` of the Swift app's `PanelView` / `SidebarView` / `FeedView` / `ActivityView`).
//!
//! The current screen and dialog are held as a discriminated union. Values that survive restarts (pane widths, activity open state,
//! sidebar collapse) go to the `KeyValueStore` under the same keys as the Swift app's `UserDefaults`.
//! Session-only values (check list expansion, the activity tab) are not persisted.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dialog::Dialog;
use crate::ids::QueryId;
use crate::kv_store::KeyValueStore;
use crate::layout::{
    DragBase, PaneHandle, PaneWidths, ACTIVITY_DEFAULT_WIDTH, FEED_DEFAULT_WIDTH, FEED_MIN_WIDTH,
    SIDEBAR_DEFAULT_WIDTH,
};
use crate::settings_file::SettingsFileError;
use crate::shell_settings::WindowStyle;
use crate::sidebar_tree::SidebarGroup;

/// The current screen. A dialog overlays the screen independently
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Main,
    Settings {
        /// The input field for adding a host. `None` means closed (it is not always shown; "Add Host" opens it)
        add_host: Option<String>,
        /// The global shortcut is being recorded (the recorder is waiting for a key press)
        recording_shortcut: bool,
        /// The user's edit in the YAML editor. `None` shows the current channels and queries
        yaml_draft: Option<YamlDraft>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YamlDraft {
    pub text: String,
    pub error: Option<SettingsFileError>,
}

/// The activity tab
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum ActivityTab {
    Unread,
    Archived,
}

/// The jump target in the feed. The UI clears it with `Action::ClearJumpTarget` after it finishes scrolling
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
pub enum JumpTarget {
    /// Query header
    Query {
        #[ts(type = "string")]
        query_id: QueryId,
    },
}

pub struct PanelState {
    store: Arc<dyn KeyValueStore>,
    pub screen: Screen,
    pub dialog: Option<Dialog>,
    pub widths: PaneWidths,
    pub activity_visible: bool,
    pub activity_tab: ActivityTab,
    pub jump_target: Option<JumpTarget>,
    /// The collapsed sidebar groups (`SidebarGroup::key`). As in the Swift app, unknown keys are kept too
    collapsed_groups: BTreeSet<String>,
    /// The PRs whose check list is expanded (`PullRequest::id`). When one PR appears in several queries, they all open together
    expanded_check_prs: BTreeSet<String>,
    drag: Option<DragBase>,
}

impl PanelState {
    const SIDEBAR_WIDTH_KEY: &'static str = "sidebarWidth";
    /// The feed width. Stored under the key of the old name, "work column"
    const FEED_WIDTH_KEY: &'static str = "workColumnWidth";
    /// The activity width. Stored under the key of the old name, "right pane"
    const ACTIVITY_WIDTH_KEY: &'static str = "rightPaneWidth";
    const ACTIVITY_VISIBLE_KEY: &'static str = "rightPaneVisible";
    const COLLAPSED_GROUPS_KEY: &'static str = "collapsedSidebarChannels";
    // A key of the old model. Read only to back-calculate the initial value when no stored value exists
    const LEGACY_POPOVER_WIDTH_KEY: &'static str = "popoverWidth";
    const LEGACY_NOTIFICATION_WIDTH_KEY: &'static str = "notificationColumnWidth";
    const LEGACY_NOTIFICATIONS_VISIBLE_KEY: &'static str = "notificationsPaneVisible";
    const LEGACY_TIMELINE_VISIBLE_KEY: &'static str = "timelinePaneVisible";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        let collapsed_groups = store
            .get(Self::COLLAPSED_GROUPS_KEY)
            .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
            .unwrap_or_default()
            .into_iter()
            .collect();
        let widths = Self::initial_widths(store.as_ref());
        let activity_visible = Self::initial_activity_visible(store.as_ref());
        Self {
            store,
            screen: Screen::Main,
            dialog: None,
            widths,
            activity_visible,
            activity_tab: ActivityTab::Unread,
            jump_target: None,
            collapsed_groups,
            expanded_check_prs: BTreeSet::new(),
            drag: None,
        }
    }

    // MARK: - Initial values

    /// Stored values are rounded on load, which neutralizes widths that earlier versions saved with a fraction.
    /// When nothing is stored (not a positive value), the default is used
    fn stored_width(store: &dyn KeyValueStore, key: &str, default: f64) -> f64 {
        read_positive(store, key).map_or(default, f64::round)
    }

    fn initial_widths(store: &dyn KeyValueStore) -> PaneWidths {
        let sidebar = Self::stored_width(store, Self::SIDEBAR_WIDTH_KEY, SIDEBAR_DEFAULT_WIDTH);
        PaneWidths {
            sidebar,
            feed: Self::initial_feed_width(store, sidebar),
            activity: Self::initial_activity_width(store),
        }
    }

    /// When nothing is stored, inherits the width of the old notification column (the pane shown by default in the old layout)
    fn initial_activity_width(store: &dyn KeyValueStore) -> f64 {
        read_positive(store, Self::ACTIVITY_WIDTH_KEY).map_or_else(
            || {
                Self::stored_width(
                    store,
                    Self::LEGACY_NOTIFICATION_WIDTH_KEY,
                    ACTIVITY_DEFAULT_WIDTH,
                )
            },
            f64::round,
        )
    }

    /// Migration from the old model (which stored the overall width `popoverWidth` and let the list take the remaining width):
    /// when no feed width is stored, it is back-calculated by subtracting the other panes from the old overall width
    fn initial_feed_width(store: &dyn KeyValueStore, sidebar: f64) -> f64 {
        if let Some(stored) = read_positive(store, Self::FEED_WIDTH_KEY) {
            return stored.round();
        }
        let Some(legacy_total) = read_positive(store, Self::LEGACY_POPOVER_WIDTH_KEY) else {
            return FEED_DEFAULT_WIDTH;
        };
        let notification =
            if read_bool(store, Self::LEGACY_NOTIFICATIONS_VISIBLE_KEY).unwrap_or(true) {
                Self::stored_width(
                    store,
                    Self::LEGACY_NOTIFICATION_WIDTH_KEY,
                    ACTIVITY_DEFAULT_WIDTH,
                ) + 1.0
            } else {
                0.0
            };
        // The old overall width was stored for a layout that included the icon rail on the right edge (40px + Divider)
        let feed = legacy_total - sidebar - 1.0 - notification - 1.0 - 40.0;
        FEED_MIN_WIDTH.max(feed.round())
    }

    /// When nothing is stored, migrates from the open state of the old two panes (timeline and notifications).
    /// If either was open, the activity inherits the open state (the old notification default was true)
    fn initial_activity_visible(store: &dyn KeyValueStore) -> bool {
        if let Some(stored) = read_bool(store, Self::ACTIVITY_VISIBLE_KEY) {
            return stored;
        }
        read_bool(store, Self::LEGACY_NOTIFICATIONS_VISIBLE_KEY).unwrap_or(true)
            || read_bool(store, Self::LEGACY_TIMELINE_VISIBLE_KEY).unwrap_or(false)
    }

    // MARK: - Screen

    /// Opens the settings screen. If it is already open, keeps the state of what is being typed
    pub fn open_settings(&mut self) {
        if matches!(self.screen, Screen::Main) {
            self.screen = Screen::Settings {
                add_host: None,
                recording_shortcut: false,
                yaml_draft: None,
            };
            self.leave_main_screen();
        }
    }

    pub fn is_recording_shortcut(&self) -> bool {
        matches!(
            self.screen,
            Screen::Settings {
                recording_shortcut: true,
                ..
            }
        )
    }

    pub fn close_settings(&mut self) {
        self.screen = Screen::Main;
    }

    /// The sidebar's "Settings" row. Closes the screen if it is open
    pub fn toggle_settings(&mut self) {
        if matches!(self.screen, Screen::Main) {
            self.open_settings();
        } else {
            self.close_settings();
        }
    }

    /// Leaving the main screen discards the feed and activity views,
    /// so the check list expansion and the activity tab return to their initial values along with the session state (the Swift app's `@State`)
    fn leave_main_screen(&mut self) {
        self.expanded_check_prs.clear();
        self.activity_tab = ActivityTab::Unread;
    }

    // MARK: - Sidebar collapse

    pub fn is_group_collapsed(&self, group: SidebarGroup) -> bool {
        self.collapsed_groups.contains(&group.key())
    }

    /// Toggles a group open or closed and persists it
    pub fn toggle_group_collapsed(&mut self, group: SidebarGroup) {
        let key = group.key();
        if !self.collapsed_groups.remove(&key) {
            self.collapsed_groups.insert(key);
        }
        if let Ok(json) = serde_json::to_string(&self.collapsed_groups) {
            self.store.set(Self::COLLAPSED_GROUPS_KEY, &json);
        }
    }

    // MARK: - Check list

    pub fn is_checks_expanded(&self, pr_id: &str) -> bool {
        self.expanded_check_prs.contains(pr_id)
    }

    pub fn toggle_checks(&mut self, pr_id: &str) {
        if !self.expanded_check_prs.remove(pr_id) {
            self.expanded_check_prs.insert(pr_id.to_owned());
        }
    }

    // MARK: - Activity

    /// Opens or closes the activity and persists it. Closing discards the view, and the tab returns to unread
    pub fn toggle_activity(&mut self) {
        self.activity_visible = !self.activity_visible;
        self.activity_tab = ActivityTab::Unread;
        self.store.set(
            Self::ACTIVITY_VISIBLE_KEY,
            if self.activity_visible {
                "true"
            } else {
                "false"
            },
        );
    }

    // MARK: - Pane widths

    /// Updates the width during a drag. The base value is the width at drag start (the first call) and is kept until the drag ends.
    /// Nothing is persisted on each frame of the drag (`end_drag` persists everything together when the drag ends).
    /// If a drag of another handle was in progress, it is treated as a new drag and the base value is taken again
    pub fn drag_pane(&mut self, handle: PaneHandle, dx: f64, style: WindowStyle) {
        if !dx.is_finite() {
            return;
        }
        let base = match self.drag {
            Some(base) if base.handle == handle => base,
            _ => self.widths.base_for(handle),
        };
        self.drag = Some(base);
        self.widths = match style {
            WindowStyle::Floating => self.widths.resized(base, dx, self.activity_visible),
            WindowStyle::Standard => {
                self.widths
                    .resized_in_standard(base, dx, self.activity_visible)
            }
        };
    }

    /// Ends the drag. Discards the base value and persists the three pane widths together
    /// The widths are rounded, so `f64` is written as an integer JSON number (`390`, not `390.0`)
    pub fn end_drag(&mut self) {
        self.drag = None;
        for (key, width) in [
            (Self::SIDEBAR_WIDTH_KEY, self.widths.sidebar),
            (Self::FEED_WIDTH_KEY, self.widths.feed),
            (Self::ACTIVITY_WIDTH_KEY, self.widths.activity),
        ] {
            self.store.set(key, &width.to_string());
        }
    }

    pub fn panel_width(&self) -> f64 {
        self.widths.panel_width(self.activity_visible)
    }

    pub fn min_width(&self) -> f64 {
        self.widths.min_width(self.activity_visible)
    }
}

/// Returns a value only when `double(forKey:)` of UserDefaults would return a positive value
fn read_positive(store: &dyn KeyValueStore, key: &str) -> Option<f64> {
    store
        .get(key)
        .and_then(|json| serde_json::from_str::<f64>(&json).ok())
        .filter(|value| *value > 0.0)
}

fn read_bool(store: &dyn KeyValueStore, key: &str) -> Option<bool> {
    store
        .get(key)
        .and_then(|json| serde_json::from_str::<bool>(&json).ok())
}

#[cfg(test)]
mod tests;

//! パネルのUI状態(Swift版 `PanelView` / `SidebarView` / `FeedView` / `ActivityView` の `@State`)。
//!
//! 現在の画面とダイアログは判別可能な和で持つ。起動間で保持する値(ペイン幅・アクティビティの開閉・
//! サイドバーの折りたたみ)は `KeyValueStore` に、Swift版の `UserDefaults` と同じキーで保存する。
//! セッション内だけの値(check一覧の展開・アクティビティのタブ)は保存しない。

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
use crate::sidebar_tree::SidebarGroup;

/// 現在の画面。ダイアログは画面と独立に重なる
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Main,
    Settings {
        /// ホスト追加の入力欄。`None` は閉じている(常設せず、「ホストを追加」で開く)
        add_host: Option<String>,
        /// グローバルショートカットを記録している(レコーダーがキー入力を待っている)
        recording_shortcut: bool,
    },
}

/// アクティビティのタブ
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum ActivityTab {
    Unread,
    Archived,
}

/// フィードのジャンプ先。UIがスクロールし終えたら `Action::ClearJumpTarget` で消す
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
    /// クエリ見出し
    Query {
        #[ts(type = "string")]
        query_id: QueryId,
    },
    /// アイテム行(`WorkItem::id`)
    Item { item_id: String },
}

pub struct PanelState {
    store: Arc<dyn KeyValueStore>,
    pub screen: Screen,
    pub dialog: Option<Dialog>,
    pub widths: PaneWidths,
    pub activity_visible: bool,
    pub activity_tab: ActivityTab,
    pub jump_target: Option<JumpTarget>,
    /// 折りたたみ中のサイドバーグループ(`SidebarGroup::key`)。Swift版と同じく、未知のキーも保持する
    collapsed_groups: BTreeSet<String>,
    /// check一覧を展開中のPR(`PullRequest::id`)。同一PRが複数クエリに表示される場合は揃って開く
    expanded_check_prs: BTreeSet<String>,
    drag: Option<DragBase>,
}

impl PanelState {
    const SIDEBAR_WIDTH_KEY: &'static str = "sidebarWidth";
    /// フィードの幅。旧称「作業列」のキーのまま
    const FEED_WIDTH_KEY: &'static str = "workColumnWidth";
    /// アクティビティの幅。旧称「右ペイン」のキーのまま
    const ACTIVITY_WIDTH_KEY: &'static str = "rightPaneWidth";
    const ACTIVITY_VISIBLE_KEY: &'static str = "rightPaneVisible";
    const COLLAPSED_GROUPS_KEY: &'static str = "collapsedSidebarChannels";
    // 旧モデルのキー。保存値がないときの初期値の逆算にだけ読む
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

    // MARK: - 初期値

    /// 保存値は丸めて読み込み、過去のバージョンが端数のまま保存した幅を無害化する。
    /// 未保存(正の値でない)なら既定値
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

    /// 未保存の場合は、旧通知列(旧デフォルトの表示ペイン)の幅を引き継ぐ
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

    /// 旧モデル(全体幅 `popoverWidth` を保存し、一覧が残り幅を取る)からの移行:
    /// フィード幅が未保存の場合は、旧全体幅から他ペインを差し引いて逆算する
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
        // 旧全体幅は右端のアイコンレール(40px + Divider)込みのレイアウトで保存されていた
        let feed = legacy_total - sidebar - 1.0 - notification - 1.0 - 40.0;
        FEED_MIN_WIDTH.max(feed.round())
    }

    /// 未保存の場合は、旧2ペイン(タイムライン・通知)の開閉状態から移行する。
    /// どちらかが開いている場合は、アクティビティも開いた状態を引き継ぐ(旧通知のデフォルトはtrue)
    fn initial_activity_visible(store: &dyn KeyValueStore) -> bool {
        if let Some(stored) = read_bool(store, Self::ACTIVITY_VISIBLE_KEY) {
            return stored;
        }
        read_bool(store, Self::LEGACY_NOTIFICATIONS_VISIBLE_KEY).unwrap_or(true)
            || read_bool(store, Self::LEGACY_TIMELINE_VISIBLE_KEY).unwrap_or(false)
    }

    // MARK: - 画面

    /// 設定画面を開く。すでに開いているときは入力中の状態を保つ
    pub fn open_settings(&mut self) {
        if matches!(self.screen, Screen::Main) {
            self.screen = Screen::Settings {
                add_host: None,
                recording_shortcut: false,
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

    /// サイドバーの「設定」行。開いていれば閉じる
    pub fn toggle_settings(&mut self) {
        if matches!(self.screen, Screen::Main) {
            self.open_settings();
        } else {
            self.close_settings();
        }
    }

    /// メイン画面を離れると、フィードとアクティビティのビューが破棄され、
    /// check一覧の展開とアクティビティのタブはセッション内の状態ごと初期値に戻る(Swift版の `@State`)
    fn leave_main_screen(&mut self) {
        self.expanded_check_prs.clear();
        self.activity_tab = ActivityTab::Unread;
    }

    // MARK: - サイドバーの折りたたみ

    pub fn is_group_collapsed(&self, group: SidebarGroup) -> bool {
        self.collapsed_groups.contains(&group.key())
    }

    /// グループの開閉を切り替えて保存する
    pub fn toggle_group_collapsed(&mut self, group: SidebarGroup) {
        let key = group.key();
        if !self.collapsed_groups.remove(&key) {
            self.collapsed_groups.insert(key);
        }
        if let Ok(json) = serde_json::to_string(&self.collapsed_groups) {
            self.store.set(Self::COLLAPSED_GROUPS_KEY, &json);
        }
    }

    // MARK: - check一覧

    pub fn is_checks_expanded(&self, pr_id: &str) -> bool {
        self.expanded_check_prs.contains(pr_id)
    }

    pub fn toggle_checks(&mut self, pr_id: &str) {
        if !self.expanded_check_prs.remove(pr_id) {
            self.expanded_check_prs.insert(pr_id.to_owned());
        }
    }

    // MARK: - アクティビティ

    /// アクティビティを開閉して保存する。閉じるとビューが破棄され、タブは未読に戻る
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

    // MARK: - ペイン幅

    /// ドラッグ中の幅を更新する。基準値はドラッグ開始時(最初の呼び出し)の幅で、確定まで保持する。
    /// ドラッグ中の毎フレームは保存しない(確定時に `end_drag` がまとめて保存する)。
    /// 別のハンドルのドラッグが途中だった場合は、新しいドラッグとして基準値を取り直す
    pub fn drag_pane(&mut self, handle: PaneHandle, dx: f64) {
        if !dx.is_finite() {
            return;
        }
        let base = match self.drag {
            Some(base) if base.handle == handle => base,
            _ => self.widths.base_for(handle),
        };
        self.drag = Some(base);
        self.widths = self.widths.resized(base, dx, self.activity_visible);
    }

    /// ドラッグの確定。基準値を捨て、3つのペイン幅をまとめて保存する
    /// 幅は丸めてあるので、`f64` の表示がそのまま整数のJSON(`390.0` ではなく `390`)になる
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
}

/// UserDefaultsの `double(forKey:)` が正の値を返す場合だけ値を返す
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

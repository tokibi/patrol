//! パネルの `ViewState` と `Action` の振る舞いのテスト。領域ごとにファイルを分ける

use std::sync::Arc;

use super::fixture::*;
use super::*;
use crate::ids::HostId;
use crate::kv_store::MemoryStore;
use crate::models::{CiState, ReviewDecision, WorkItem};
use crate::view_state::{
    ActivityView, FeedView, ScreenView, SettingsView, SidebarGroupView, SidebarView,
};

mod activity;
mod dialogs;
mod feed;
mod language;
mod panes;
mod settings;
mod sidebar;
mod wire;

/// 操作を渡して、返ったシェルの処理を受け取る
fn act(fixture: &mut Fixture, action: Action) -> Vec<Effect> {
    fixture.core.dispatch(action)
}

fn sidebar(fixture: &Fixture) -> SidebarView {
    fixture.core.view().sidebar
}

fn group(fixture: &Fixture, index: usize) -> SidebarGroupView {
    sidebar(fixture).groups.remove(index)
}

fn feed(fixture: &Fixture) -> FeedView {
    match fixture.core.view().screen {
        ScreenView::Main { feed, .. } => feed,
        ScreenView::Settings { .. } => panic!("メイン画面ではない"),
    }
}

fn activity(fixture: &Fixture) -> Option<ActivityView> {
    match fixture.core.view().screen {
        ScreenView::Main { activity, .. } => activity,
        ScreenView::Settings { .. } => panic!("メイン画面ではない"),
    }
}

fn settings(fixture: &Fixture) -> SettingsView {
    match fixture.core.view().screen {
        ScreenView::Settings { settings } => settings,
        ScreenView::Main { .. } => panic!("設定画面ではない"),
    }
}

/// 保存先から読み直したクエリ定義の名前
fn stored_query_names(fixture: &Fixture) -> Vec<String> {
    QueryConfigStore::new(fixture.store.clone())
        .load(&crate::test_support::ja_names())
        .into_iter()
        .map(|query| query.name)
        .collect()
}

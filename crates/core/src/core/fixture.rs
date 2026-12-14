//! A fixture with a store and a clock, reused by the core tests

use crate::locale::Locale;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use super::*;
use crate::channels::ChannelConfig;
use crate::ids::SequentialIdGenerator;
use crate::ids::TimelineEventId;
use crate::kv_store::MemoryStore;
use crate::models::Snapshot;
use crate::test_data::{self, at};
use crate::test_support as td;
use crate::timeline::{TimelineEvent, TimelineEventKind};
use chrono::{DateTime, Utc};

pub(super) const START: i64 = 1_800_000_000;

/// A core with a seeded store and a clock that can be advanced
pub(super) struct Fixture {
    pub core: Core,
    pub store: Arc<MemoryStore>,
    pub now: Arc<AtomicI64>,
}

impl Fixture {
    pub(super) fn set_time(&self, seconds: i64) {
        self.now.store(seconds, Ordering::SeqCst);
    }
}

pub(super) fn fixed_clock(now: &Arc<AtomicI64>) -> Clock {
    let now = Arc::clone(now);
    Box::new(move || at(now.load(Ordering::SeqCst)))
}

/// A clock that advances 1 second on each call. How many times the clock is read in a tick shows up in the time difference
pub(super) fn seed(
    store: &Arc<MemoryStore>,
    channels: &[ChannelConfig],
    queries: &[QueryConfig],
    hosts: &[GitHubHost],
) {
    // Sets the seeded flag of "通知なし" and has only the stored channels loaded
    store.set("channels.v1.mutedSeeded", "true");
    ChannelConfigStore::new(store.clone()).save(channels);
    QueryConfigStore::new(store.clone()).save(queries);
    HostStore::new(store.clone()).save(hosts);
}

pub(super) fn exported_yaml(fixture: &mut Fixture) -> String {
    let effects = fixture.core.dispatch(Action::ExportSettings);
    let [Effect::ExportSettings { text }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    text.clone()
}

pub(super) fn new_core(store: &Arc<MemoryStore>) -> Fixture {
    new_core_with_locale(store, Locale::Ja)
}

pub(super) fn new_core_with_locale(store: &Arc<MemoryStore>, system_locale: Locale) -> Fixture {
    let now = Arc::new(AtomicI64::new(START));
    let core = Core::new(
        store.clone(),
        fixed_clock(&now),
        Box::new(SequentialIdGenerator::new()),
        system_locale,
        crate::test_support::initial_names,
    );
    Fixture {
        core,
        store: store.clone(),
        now,
    }
}

/// A channel that sends notifications and shows a badge (told apart by the name of the first query for the count)
pub(super) fn work() -> ChannelConfig {
    ChannelConfig {
        name: "仕事".to_owned(),
        symbol_name: "briefcase".to_owned(),
        shows_in_menu_bar: true,
        notify_on_new_match: true,
        notify_on_ci_change: true,
        notify_on_review_decision: true,
        notify_on_new_comment: true,
        ..td::channel(0x01, "仕事")
    }
}

/// A channel that is not shown in the menu bar and notifies nothing
pub(super) fn quiet() -> ChannelConfig {
    ChannelConfig {
        name: "静か".to_owned(),
        symbol_name: "moon".to_owned(),
        shows_in_menu_bar: false,
        notify_on_new_match: false,
        notify_on_ci_change: false,
        notify_on_review_decision: false,
        notify_on_new_comment: false,
        ..td::channel(0x02, "静か")
    }
}

pub(super) fn work_query() -> QueryConfig {
    td::query_with(0x11, "仕事のクエリ", work().id)
}

pub(super) fn quiet_query() -> QueryConfig {
    td::query_with(0x12, "静かなクエリ", quiet().id)
}

pub(super) fn two_channel_fixture() -> Fixture {
    let store = Arc::new(MemoryStore::new());
    seed(
        &store,
        &[work(), quiet()],
        &[work_query(), quiet_query()],
        &[GitHubHost::dot_com()],
    );
    new_core(&store)
}

pub(super) fn snapshot_of(items: &[(&QueryConfig, &[&str])]) -> Snapshot {
    td::snapshot(
        items
            .iter()
            .map(|(query, ids)| {
                td::query_snapshot(query.id, ids.iter().map(|id| td::pr_item(id)).collect())
            })
            .collect(),
    )
}

pub(super) fn timeline_event(
    id: u128,
    query: &QueryConfig,
    archived_at: Option<DateTime<Utc>>,
) -> TimelineEvent {
    TimelineEvent {
        id: TimelineEventId::from_u128(0xEEEE_EEEE_0000_4000_8000_0000_0000_0000 + id),
        occurred_at: at(START - 100),
        kind: TimelineEventKind::NewMatch,
        query_id: Some(query.id),
        title: "t".to_owned(),
        repository: "o/r".to_owned(),
        number: Some(i64::try_from(id).unwrap()),
        url: test_data::url("https://github.com/o/r/pull/1"),
        reason: None,
        comment_author: None,
        comment_excerpt: None,
        approved_by: None,
        failed_check_count: None,
        archived_at,
    }
}

/// A channel row of the sidebar (name, unique count, whether selected)
pub(super) const IMPORT_TEXT: &str = "version: 1
channels:
  - name: 取り込み
    symbol: star
    queries:
      - name: GHESのレビュー
        query: is:open is:pr
        host: ghes.example.com
      - name: 既定ホスト
        query: is:open
";

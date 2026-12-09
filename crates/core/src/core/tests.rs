use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use chrono::{DateTime, Utc};
use futures::executor::block_on;

use super::*;
use crate::auth::command_runner::test_double::FakeRunner;
use crate::channels::ChannelConfig;
use crate::github::transport::test_double::{response, StubTransport};
use crate::ids::{QueryId, SequentialIdGenerator};
use crate::kv_store::MemoryStore;
use crate::models::{CiState, QuerySnapshot, ReviewDecision, Snapshot, WorkItem};
use crate::polling::Event;
use crate::test_data::{self, at};
use crate::test_support as td;
use crate::timeline::TimelineEventKind;
use crate::StatusView;

const START: i64 = 1_800_000_000;

/// シードを済ませた保存先と、時刻を進められる時計を持つコア
struct Fixture {
    core: Core,
    store: Arc<MemoryStore>,
    now: Arc<AtomicI64>,
}

impl Fixture {
    fn set_time(&self, seconds: i64) {
        self.now.store(seconds, Ordering::SeqCst);
    }
}

fn fixed_clock(now: &Arc<AtomicI64>) -> Clock {
    let now = Arc::clone(now);
    Box::new(move || at(now.load(Ordering::SeqCst)))
}

/// 呼び出すたびに1秒進む時計。tickの中で時計を何回読んだかが時刻の差に出る
fn ticking_clock() -> Clock {
    let now = AtomicI64::new(START);
    Box::new(move || at(now.fetch_add(1, Ordering::SeqCst)))
}

fn seed(
    store: &Arc<MemoryStore>,
    channels: &[ChannelConfig],
    queries: &[QueryConfig],
    hosts: &[GitHubHost],
) {
    // 「通知なし」の補完済みフラグを立て、保存したチャンネルだけを読ませる
    store.set("channels.v1.mutedSeeded", "true");
    ChannelConfigStore::new(store.clone()).save(channels);
    QueryConfigStore::new(store.clone()).save(queries);
    HostStore::new(store.clone()).save(hosts);
}

fn new_core(store: &Arc<MemoryStore>) -> Fixture {
    let now = Arc::new(AtomicI64::new(START));
    let core = Core::new(
        store.clone(),
        fixed_clock(&now),
        Box::new(SequentialIdGenerator::new()),
    );
    Fixture {
        core,
        store: store.clone(),
        now,
    }
}

/// 通知もバッジも出すチャンネル(件数は先頭のクエリ名で見分ける)
fn work() -> ChannelConfig {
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

/// メニューバーに出さず、何も通知しないチャンネル
fn quiet() -> ChannelConfig {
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

fn work_query() -> QueryConfig {
    td::query_with(0x11, "仕事のクエリ", work().id)
}

fn quiet_query() -> QueryConfig {
    td::query_with(0x12, "静かなクエリ", quiet().id)
}

fn two_channel_fixture() -> Fixture {
    let store = Arc::new(MemoryStore::new());
    seed(
        &store,
        &[work(), quiet()],
        &[work_query(), quiet_query()],
        &[GitHubHost::dot_com()],
    );
    new_core(&store)
}

fn snapshot_of(items: &[(&QueryConfig, &[&str])]) -> Snapshot {
    td::snapshot(
        items
            .iter()
            .map(|(query, ids)| {
                td::query_snapshot(query.id, ids.iter().map(|id| td::pr_item(id)).collect())
            })
            .collect(),
    )
}

fn new_match(query: &QueryConfig, pr_id: &str) -> Event {
    Event::NewMatch {
        query: query.clone(),
        item: td::pr_item(pr_id),
    }
}

fn timeline_id(n: usize) -> TimelineEventId {
    let mut generator = SequentialIdGenerator::new();
    let mut id = generator.new_uuid();
    for _ in 1..n {
        id = generator.new_uuid();
    }
    TimelineEventId::from(id)
}

fn timeline_event(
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

fn counts(core: &Core) -> Vec<(String, usize, bool)> {
    core.view()
        .channels
        .into_iter()
        .map(|channel| (channel.name, channel.count, channel.selected))
        .collect()
}

// MARK: - 起動

#[test]
fn new_shows_the_saved_snapshot_and_timeline_before_the_first_tick() {
    let store = Arc::new(MemoryStore::new());
    seed(
        &store,
        &[work(), quiet()],
        &[work_query(), quiet_query()],
        &[GitHubHost::dot_com()],
    );
    SnapshotStore::new(store.clone()).save(&snapshot_of(&[
        (&work_query(), &["PR_1", "PR_2"]),
        (&quiet_query(), &["PR_3"]),
    ]));
    let events = vec![timeline_event(1, &work_query(), None)];
    TimelineStore::new(store.clone()).append(events.clone());

    let fixture = new_core(&store);

    assert_eq!(
        counts(&fixture.core),
        [("仕事".to_owned(), 2, true), ("静か".to_owned(), 1, false)]
    );
    assert_eq!(fixture.core.state.timeline_events, events);
    assert_eq!(fixture.core.view().status, StatusView::SettingUp);
    assert_eq!(fixture.core.view().last_updated, None);
}

#[test]
fn new_without_saved_data_starts_with_the_seeded_channels() {
    let fixture = new_core(&Arc::new(MemoryStore::new()));

    let view = fixture.core.view();
    let names: Vec<_> = view.channels.iter().map(|channel| &*channel.name).collect();
    assert_eq!(names, ["デフォルト", "通知なし"]);
    assert!(view.channels[0].selected);
    assert!(view.channels.iter().all(|channel| channel.count == 0));
    assert!(fixture.core.state.timeline_events.is_empty());
    assert!(fixture.core.state.snapshot.is_none());
}

// MARK: - dispatch

#[test]
fn select_channel_updates_the_view_and_is_persisted() {
    let mut fixture = two_channel_fixture();

    let effects = fixture.core.dispatch(Action::SelectChannel {
        channel_id: quiet().id,
    });

    assert_eq!(effects, Effects::default());
    assert_eq!(
        counts(&fixture.core),
        [("仕事".to_owned(), 0, false), ("静か".to_owned(), 0, true)]
    );
    let restarted = new_core(&fixture.store);
    assert!(restarted.core.view().channels[1].selected);
}

#[test]
fn select_unknown_channel_falls_back_to_the_first_channel() {
    let mut fixture = two_channel_fixture();
    fixture.core.dispatch(Action::SelectChannel {
        channel_id: quiet().id,
    });

    fixture.core.dispatch(Action::SelectChannel {
        channel_id: ChannelId::from_u128(0xDEAD),
    });

    let view = fixture.core.view();
    assert!(view.channels[0].selected);
    assert!(!view.channels[1].selected);
}

#[test]
fn refresh_now_asks_the_shell_to_refresh() {
    let mut fixture = two_channel_fixture();

    assert_eq!(
        fixture.core.dispatch(Action::RefreshNow),
        Effects { refresh_now: true }
    );
}

#[test]
fn archive_timeline_action_archives_the_channel_and_asks_for_nothing() {
    let mut fixture = two_channel_fixture();
    TimelineStore::new(fixture.store.clone()).append(vec![timeline_event(1, &work_query(), None)]);
    fixture.core.state.timeline_events = TimelineStore::new(fixture.store.clone()).load();
    fixture.set_time(START + 5);

    let effects = fixture.core.dispatch(Action::ArchiveTimeline {
        channel_id: work().id,
    });

    assert_eq!(effects, Effects::default());
    assert_eq!(
        fixture.core.state.timeline_events[0].archived_at,
        Some(at(START + 5))
    );
}

#[test]
fn action_deserializes_from_the_wire_format() {
    let id = work().id;
    let select: Action =
        serde_json::from_str(&format!(r#"{{"type":"selectChannel","channelId":"{id}"}}"#)).unwrap();
    assert_eq!(select, Action::SelectChannel { channel_id: id });
    let refresh: Action = serde_json::from_str(r#"{"type":"refreshNow"}"#).unwrap();
    assert_eq!(refresh, Action::RefreshNow);
    let archive: Action = serde_json::from_str(&format!(
        r#"{{"type":"archiveTimeline","channelId":"{id}"}}"#
    ))
    .unwrap();
    assert_eq!(archive, Action::ArchiveTimeline { channel_id: id });
}

#[test]
fn view_serializes_with_camel_case_fields() {
    let mut fixture = two_channel_fixture();
    let until = at(START + 60);
    fixture
        .core
        .finish_tick(TickOutcome::Failed(TickError::RateLimited {
            until: Some(until),
        }));

    let json = serde_json::to_value(fixture.core.view()).unwrap();

    assert_eq!(json["channels"][0]["name"], "仕事");
    assert_eq!(json["channels"][0]["symbol"], "briefcase");
    assert_eq!(json["channels"][0]["selected"], true);
    assert_eq!(json["channels"][0]["id"], work().id.to_string());
    assert_eq!(json["status"]["kind"], "rateLimited");
    assert_eq!(json["status"]["until"], "2027-01-15T08:01:00Z");
    assert_eq!(json["lastUpdated"], serde_json::Value::Null);
}

// MARK: - begin_tick

#[test]
fn begin_tick_rereads_queries_hosts_and_channels_from_the_stores() {
    let mut fixture = two_channel_fixture();
    let first = fixture.core.begin_tick();
    assert_eq!(first.configs, [work_query(), quiet_query()]);
    assert_eq!(first.hosts, [GitHubHost::dot_com()]);

    let ghes = test_data::ghes();
    let added = td::query_with(0x13, "追加", work().id);
    ChannelConfigStore::new(fixture.store.clone()).save(&[quiet()]);
    QueryConfigStore::new(fixture.store.clone()).save(std::slice::from_ref(&added));
    HostStore::new(fixture.store.clone()).save(&[GitHubHost::dot_com(), ghes.clone()]);

    let second = fixture.core.begin_tick();

    assert_eq!(second.configs, [added]);
    assert_eq!(second.hosts, [GitHubHost::dot_com(), ghes]);
    let names: Vec<_> = fixture
        .core
        .view()
        .channels
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, ["静か"], "チャンネル定義も読み直される");
}

// MARK: - finish_tick

#[test]
fn finish_tick_success_updates_the_state_and_writes_the_snapshot() {
    let mut fixture = two_channel_fixture();
    fixture.core.begin_tick();
    fixture.set_time(START + 30);
    let snapshot = snapshot_of(&[(&work_query(), &["PR_1"])]);

    let notifications = fixture
        .core
        .finish_tick(TickOutcome::Updated(snapshot.clone(), Vec::new()));

    assert!(notifications.is_empty());
    let view = fixture.core.view();
    assert_eq!(view.status, StatusView::Ok);
    assert_eq!(view.last_updated, Some(at(START + 30)));
    assert_eq!(view.channels[0].count, 1);
    assert_eq!(fixture.core.state.snapshot, Some(snapshot.clone()));
    assert_eq!(
        SnapshotStore::new(fixture.store.clone()).load(),
        Some(snapshot)
    );
}

#[test]
fn finish_tick_success_records_the_timeline_with_one_timestamp_and_generated_ids() {
    let store = Arc::new(MemoryStore::new());
    seed(
        &store,
        &[work(), quiet()],
        &[work_query(), quiet_query()],
        &[],
    );
    let mut core = Core::new(
        store.clone(),
        ticking_clock(),
        Box::new(SequentialIdGenerator::new()),
    );
    let events = vec![
        new_match(&work_query(), "PR_1"),
        new_match(&quiet_query(), "PR_2"),
        new_match(&work_query(), "PR_3"),
    ];

    core.finish_tick(TickOutcome::Updated(td::snapshot(Vec::new()), events));

    let recorded = &core.state.timeline_events;
    let ids: Vec<_> = recorded.iter().map(|event| event.id).collect();
    assert_eq!(ids, [timeline_id(1), timeline_id(2), timeline_id(3)]);
    let last_updated = core.view().last_updated.unwrap();
    assert!(recorded
        .iter()
        .all(|event| event.occurred_at == last_updated));
    assert_eq!(
        recorded
            .iter()
            .map(|event| event.query_id)
            .collect::<Vec<_>>(),
        [
            Some(work_query().id),
            Some(quiet_query().id),
            Some(work_query().id)
        ]
    );
    assert_eq!(&TimelineStore::new(store).load(), recorded, "永続化される");
}

#[test]
fn finish_tick_success_prepends_new_events_to_the_existing_timeline() {
    let mut fixture = two_channel_fixture();
    let old = timeline_event(1, &work_query(), None);
    TimelineStore::new(fixture.store.clone()).append(vec![old.clone()]);
    fixture.core.state.timeline_events = vec![old.clone()];

    fixture.core.finish_tick(TickOutcome::Updated(
        td::snapshot(Vec::new()),
        vec![new_match(&work_query(), "PR_1")],
    ));

    let recorded = &fixture.core.state.timeline_events;
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[1], old);
    assert_ne!(recorded[0].id, old.id);
}

#[test]
fn finish_tick_without_events_leaves_the_timeline_untouched() {
    let mut fixture = two_channel_fixture();

    fixture
        .core
        .finish_tick(TickOutcome::Updated(td::snapshot(Vec::new()), Vec::new()));

    assert!(fixture.core.state.timeline_events.is_empty());
    assert_eq!(fixture.store.get("timeline.v1"), None, "書き込まない");
}

#[test]
fn finish_tick_returns_notifications_that_respect_the_channel_toggles() {
    let mut fixture = two_channel_fixture();
    let events = vec![
        new_match(&work_query(), "PR_1"),
        new_match(&quiet_query(), "PR_2"),
    ];

    let notifications = fixture.core.finish_tick(TickOutcome::Updated(
        td::snapshot(Vec::new()),
        events.clone(),
    ));

    assert_eq!(
        notifications,
        notifier::contents(&events[..1], &[work()]),
        "通知がONの仕事チャンネルの1件だけ"
    );
    assert_eq!(notifications.len(), 1);
    assert_eq!(
        fixture.core.state.timeline_events.len(),
        2,
        "タイムラインは通知のトグルと独立に両方記録する"
    );
}

#[test]
fn finish_tick_notifies_with_the_channels_read_at_the_tick_start() {
    let mut fixture = two_channel_fixture();
    ChannelConfigStore::new(fixture.store.clone()).save(&[ChannelConfig {
        notify_on_new_match: false,
        ..work()
    }]);
    fixture.core.begin_tick();

    let notifications = fixture.core.finish_tick(TickOutcome::Updated(
        td::snapshot(Vec::new()),
        vec![new_match(&work_query(), "PR_1")],
    ));

    assert!(notifications.is_empty());
}

#[test]
fn finish_tick_failure_maps_each_kind_and_keeps_the_previous_result() {
    let mut fixture = two_channel_fixture();
    let snapshot = snapshot_of(&[(&work_query(), &["PR_1"])]);
    fixture.set_time(START + 10);
    fixture
        .core
        .finish_tick(TickOutcome::Updated(snapshot.clone(), Vec::new()));
    fixture.set_time(START + 99);
    let until = at(START + 600);

    let cases = [
        (TickError::Network, StatusView::NetworkError),
        (TickError::Auth, StatusView::AuthError),
        (
            TickError::RateLimited { until: Some(until) },
            StatusView::RateLimited { until: Some(until) },
        ),
        (
            TickError::RateLimited { until: None },
            StatusView::RateLimited { until: None },
        ),
    ];
    for (error, expected) in cases {
        let notifications = fixture.core.finish_tick(TickOutcome::Failed(error));

        assert!(notifications.is_empty());
        let view = fixture.core.view();
        assert_eq!(view.status, expected);
        assert_eq!(
            view.last_updated,
            Some(at(START + 10)),
            "最終成功時刻は変えない"
        );
        assert_eq!(view.channels[0].count, 1, "前回の取得結果を保持する");
    }
    assert_eq!(fixture.core.state.snapshot, Some(snapshot));
}

#[test]
fn finish_tick_failure_does_not_write_anything() {
    let mut fixture = two_channel_fixture();

    fixture
        .core
        .finish_tick(TickOutcome::Failed(TickError::Auth));

    assert_eq!(fixture.store.get("snapshot.v1"), None);
    assert_eq!(fixture.store.get("timeline.v1"), None);
}

#[test]
fn finish_tick_success_clears_a_previous_failure() {
    let mut fixture = two_channel_fixture();
    fixture
        .core
        .finish_tick(TickOutcome::Failed(TickError::Network));

    fixture
        .core
        .finish_tick(TickOutcome::Updated(td::snapshot(Vec::new()), Vec::new()));

    assert_eq!(fixture.core.view().status, StatusView::Ok);
}

// MARK: - archive_timeline

#[test]
fn archive_timeline_archives_only_the_unread_events_of_the_given_channel() {
    let mut fixture = two_channel_fixture();
    let already = at(START - 50);
    let store = TimelineStore::new(fixture.store.clone());
    store.append(vec![
        timeline_event(1, &work_query(), None),
        timeline_event(2, &quiet_query(), None),
        timeline_event(3, &work_query(), Some(already)),
        timeline_event(4, &work_query(), None),
    ]);
    fixture.core.state.timeline_events = store.load();
    fixture.set_time(START + 7);

    fixture.core.archive_timeline(Some(work().id));

    let archived_at: Vec<_> = fixture
        .core
        .state
        .timeline_events
        .iter()
        .map(|event| event.archived_at)
        .collect();
    assert_eq!(
        archived_at,
        [
            Some(at(START + 7)),
            None,
            Some(already),
            Some(at(START + 7))
        ],
        "他チャンネルと、アーカイブ済みの時刻は変えない"
    );
    assert_eq!(
        store.load(),
        fixture.core.state.timeline_events,
        "永続化される"
    );
}

#[test]
fn archive_timeline_without_a_channel_targets_the_default_channel() {
    let store = Arc::new(MemoryStore::new());
    let default_query = td::query_with(0x21, "既定", ChannelConfig::DEFAULT_CHANNEL_ID);
    seed(
        &store,
        &[ChannelConfig::default_channel(), quiet()],
        &[default_query.clone(), quiet_query()],
        &[],
    );
    let timeline = TimelineStore::new(store.clone());
    timeline.append(vec![
        timeline_event(1, &default_query, None),
        timeline_event(2, &quiet_query(), None),
    ]);
    let mut fixture = new_core(&store);

    fixture.core.archive_timeline(None);

    let archived: Vec<_> = fixture
        .core
        .state
        .timeline_events
        .iter()
        .map(TimelineEvent::is_archived)
        .collect();
    assert_eq!(archived, [true, false]);
}

// MARK: - reload_channels

#[test]
fn reload_channels_reads_only_the_channel_definitions() {
    let mut fixture = two_channel_fixture();
    ChannelConfigStore::new(fixture.store.clone()).save(&[quiet()]);
    QueryConfigStore::new(fixture.store.clone()).save(&[]);

    fixture.core.reload_channels();

    let names: Vec<_> = fixture
        .core
        .view()
        .channels
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, ["静か"]);
    assert_eq!(
        fixture.core.state.configs,
        [work_query(), quiet_query()],
        "クエリ定義は次のtickまで変わらない"
    );
}

// MARK: - 設定ファイル

const IMPORT_TEXT: &str = "version: 1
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

#[test]
fn decode_settings_file_saves_nothing_and_takes_ids_from_the_generator() {
    let mut fixture = two_channel_fixture();

    let imported = fixture.core.decode_settings_file(IMPORT_TEXT).unwrap();

    let expected = settings_file::decode(
        IMPORT_TEXT,
        &[GitHubHost::dot_com()],
        &mut SequentialIdGenerator::new(),
    )
    .unwrap();
    assert_eq!(imported, expected);
    assert_eq!(imported.added_hosts.len(), 1);
    assert_eq!(imported.added_hosts[0].hostname, "ghes.example.com");
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone()).load(),
        [work(), quiet()]
    );
    assert_eq!(QueryConfigStore::new(fixture.store.clone()).load().len(), 2);
    assert_eq!(
        HostStore::new(fixture.store.clone()).load(),
        [GitHubHost::dot_com()]
    );
}

#[test]
fn decode_settings_file_reports_the_error_line() {
    let mut fixture = two_channel_fixture();

    let error = fixture
        .core
        .decode_settings_file("version: 2\nchannels: []\n")
        .unwrap_err();

    assert_eq!(error.line, Some(1));
}

#[test]
fn apply_imported_settings_replaces_channels_and_queries_and_adds_unknown_hosts() {
    let mut fixture = two_channel_fixture();
    let imported = fixture.core.decode_settings_file(IMPORT_TEXT).unwrap();

    let effects = fixture.core.apply_imported_settings(&imported);

    assert_eq!(effects, Effects { refresh_now: true });
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone()).load(),
        imported.channels
    );
    assert_eq!(
        QueryConfigStore::new(fixture.store.clone()).load(),
        imported.queries
    );
    let hosts = HostStore::new(fixture.store.clone()).load();
    assert_eq!(hosts.len(), 2);
    assert_eq!(hosts[0], GitHubHost::dot_com(), "既存のホストは残る");
    assert_eq!(hosts[1].hostname, "ghes.example.com");
    // 画面とポーリングに即時反映される
    let names: Vec<_> = fixture
        .core
        .view()
        .channels
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, ["取り込み"]);
    let tick = fixture.core.begin_tick();
    assert_eq!(tick.configs, imported.queries);
    assert_eq!(tick.configs.len(), 2);
    assert_eq!(tick.hosts, hosts);
}

#[test]
fn apply_imported_settings_updates_the_state_without_waiting_for_a_tick() {
    let mut fixture = two_channel_fixture();
    let imported = fixture.core.decode_settings_file(IMPORT_TEXT).unwrap();

    fixture.core.apply_imported_settings(&imported);

    assert_eq!(fixture.core.state.configs, imported.queries);
    assert_eq!(fixture.core.state.hosts.len(), 2);
    assert_eq!(fixture.core.state.channels, imported.channels);
}

#[test]
fn export_settings_file_writes_the_stored_definitions() {
    let fixture = two_channel_fixture();

    let text = fixture.core.export_settings_file().unwrap();

    let expected = settings_file::export(
        &[work(), quiet()],
        &[work_query(), quiet_query()],
        &[GitHubHost::dot_com()],
    )
    .unwrap();
    assert_eq!(text, expected);
}

#[test]
fn export_reads_the_stores_not_the_state_of_the_last_tick() {
    let fixture = two_channel_fixture();
    // 保存先だけを変える(Swift版はexportの度にストアから読む)
    ChannelConfigStore::new(fixture.store.clone()).save(&[quiet()]);

    let text = fixture.core.export_settings_file().unwrap();

    assert!(text.contains("静か"));
    assert!(!text.contains("仕事"));
}

#[test]
fn export_settings_file_fails_for_a_query_of_an_unknown_host() {
    let store = Arc::new(MemoryStore::new());
    let orphan = QueryConfig {
        host_id: Some(test_data::unique_host_id()),
        ..work_query()
    };
    seed(&store, &[work()], &[orphan], &[GitHubHost::dot_com()]);

    assert!(new_core(&store).core.export_settings_file().is_err());
}

#[test]
fn exported_settings_import_into_another_core() {
    let source = two_channel_fixture();
    let text = source.core.export_settings_file().unwrap();
    let mut target = new_core(&Arc::new(MemoryStore::new()));

    let imported = target.core.decode_settings_file(&text).unwrap();
    target.core.apply_imported_settings(&imported);

    assert_eq!(imported.channels, [work(), quiet()]);
    assert_eq!(imported.queries, [work_query(), quiet_query()]);
}

// MARK: - メニューバー

fn ci_failing_item(id: &str) -> WorkItem {
    WorkItem::PullRequest(Box::new(td::pr_with(
        id,
        CiState::Failure,
        ReviewDecision::None,
    )))
}

fn menu_bar_fixture(channels: &[ChannelConfig], queries: &[QueryConfig]) -> Fixture {
    let store = Arc::new(MemoryStore::new());
    seed(&store, channels, queries, &[GitHubHost::dot_com()]);
    new_core(&store)
}

fn segments(core: &Core) -> Vec<(ChannelId, String, usize)> {
    core.menu_bar()
        .segments
        .into_iter()
        .map(|segment| (segment.channel_id, segment.symbol, segment.count))
        .collect()
}

#[test]
fn menu_bar_is_empty_before_the_first_snapshot() {
    let fixture = menu_bar_fixture(&[work()], &[work_query()]);

    assert_eq!(
        fixture.core.menu_bar(),
        MenuBarState {
            segments: Vec::new(),
            has_ci_failure: false
        }
    );
}

#[test]
fn menu_bar_lists_the_visible_channels_in_channel_order_with_unique_counts() {
    let first = ChannelConfig {
        symbol_name: "eye".to_owned(),
        ..td::channel(0x0A, "A")
    };
    let hidden = ChannelConfig {
        shows_in_menu_bar: false,
        ..td::channel(0x0B, "B")
    };
    let last = ChannelConfig {
        symbol_name: "bolt".to_owned(),
        ..td::channel(0x0C, "C")
    };
    let q_first_1 = td::query_with(0x31, "a1", first.id);
    let q_first_2 = td::query_with(0x32, "a2", first.id);
    let q_hidden = td::query_with(0x33, "b", hidden.id);
    let q_last = td::query_with(0x34, "c", last.id);
    // 保存順は C, A, B。メニューバーはチャンネルの並び順(IDや件数の順ではない)
    let mut fixture = menu_bar_fixture(
        &[last.clone(), first.clone(), hidden.clone()],
        &[
            q_first_1.clone(),
            q_first_2.clone(),
            q_hidden.clone(),
            q_last.clone(),
        ],
    );

    fixture.core.finish_tick(TickOutcome::Updated(
        snapshot_of(&[
            (&q_first_1, &["PR_1", "PR_2"]),
            (&q_first_2, &["PR_2", "PR_3"]),
            (&q_hidden, &["PR_4"]),
            (&q_last, &[]),
        ]),
        Vec::new(),
    ));

    assert_eq!(
        segments(&fixture.core),
        [
            (last.id, "bolt".to_owned(), 0),
            (first.id, "eye".to_owned(), 3),
        ],
        "件数は0でも出し、同一アイテムは1件に数える"
    );
}

#[test]
fn menu_bar_flags_a_ci_failure_only_in_channels_that_notify_on_ci_changes() {
    let watching = ChannelConfig {
        notify_on_ci_change: true,
        ..td::channel(0x0A, "見張る")
    };
    let ignoring = ChannelConfig {
        notify_on_ci_change: false,
        ..td::channel(0x0B, "見張らない")
    };
    let q_watching = td::query_with(0x41, "w", watching.id);
    let q_ignoring = td::query_with(0x42, "i", ignoring.id);
    let queries = [q_watching.clone(), q_ignoring.clone()];
    let failing = |query: &QueryConfig| {
        td::snapshot(vec![QuerySnapshot {
            items: vec![ci_failing_item("PR_F")],
            ..td::query_snapshot(query.id, Vec::new())
        }])
    };

    let mut fixture = menu_bar_fixture(&[watching.clone(), ignoring.clone()], &queries);
    fixture
        .core
        .finish_tick(TickOutcome::Updated(failing(&q_ignoring), Vec::new()));
    assert!(!fixture.core.menu_bar().has_ci_failure);

    fixture
        .core
        .finish_tick(TickOutcome::Updated(failing(&q_watching), Vec::new()));
    assert!(fixture.core.menu_bar().has_ci_failure);
}

#[test]
fn menu_bar_ci_failure_does_not_depend_on_having_segments() {
    let hidden = ChannelConfig {
        shows_in_menu_bar: false,
        notify_on_ci_change: true,
        ..td::channel(0x0A, "A")
    };
    let query = td::query_with(0x51, "q", hidden.id);
    let mut fixture = menu_bar_fixture(&[hidden], std::slice::from_ref(&query));

    fixture.core.finish_tick(TickOutcome::Updated(
        td::snapshot(vec![td::query_snapshot(
            query.id,
            vec![ci_failing_item("PR_F")],
        )]),
        Vec::new(),
    ));

    let menu_bar = fixture.core.menu_bar();
    assert!(menu_bar.segments.is_empty());
    assert!(menu_bar.has_ci_failure);
}

#[test]
fn menu_bar_follows_a_channel_reload() {
    let mut fixture = menu_bar_fixture(&[work(), quiet()], &[work_query()]);
    fixture.core.finish_tick(TickOutcome::Updated(
        snapshot_of(&[(&work_query(), &["PR_1"])]),
        Vec::new(),
    ));
    assert_eq!(segments(&fixture.core).len(), 1);

    ChannelConfigStore::new(fixture.store.clone()).save(&[
        ChannelConfig {
            shows_in_menu_bar: false,
            ..work()
        },
        quiet(),
    ]);
    fixture.core.reload_channels();

    assert!(segments(&fixture.core).is_empty());
}

// MARK: - polling_service

fn request_token(transport: &StubTransport, index: usize) -> String {
    transport.requests()[index]
        .header("Authorization")
        .unwrap()
        .to_owned()
}

#[test]
fn polling_service_fetches_with_the_gh_token_and_refreshes_it_after_a_401() {
    let runner = Arc::new(FakeRunner::new(vec![
        Ok("first\n".to_owned()),
        Ok("second\n".to_owned()),
    ]));
    let calls = AtomicUsize::new(0);
    let transport = Arc::new(StubTransport::new(move |_| {
        if calls.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok(response(401, &[], Vec::new()))
        } else {
            Ok(response(
                200,
                &[],
                br#"{"data":{"q0":{"nodes":[]}}}"#.to_vec(),
            ))
        }
    }));
    let mut service = polling_service(transport.clone(), runner.clone(), Box::new(|| at(START)));

    let outcome = block_on(service.tick(&[test_data::query()], &[GitHubHost::dot_com()]));

    assert!(matches!(outcome, TickOutcome::Updated(_, ref events) if events.is_empty()));
    assert_eq!(transport.requests().len(), 2);
    assert_eq!(request_token(&transport, 0), "Bearer first");
    assert_eq!(
        request_token(&transport, 1),
        "Bearer second",
        "401のあとはトークンを取り直す"
    );
    let hostnames: Vec<_> = runner
        .calls()
        .iter()
        .map(|call| call.arguments.last().cloned().unwrap())
        .collect();
    assert_eq!(hostnames, ["github.com", "github.com"]);
}

#[test]
fn polling_service_uses_the_endpoint_and_token_of_each_host() {
    let runner = Arc::new(FakeRunner::new(vec![
        Ok("dot\n".to_owned()),
        Ok("ghes\n".to_owned()),
    ]));
    let transport = Arc::new(StubTransport::responding(
        200,
        r#"{"data":{"q0":{"nodes":[]}}}"#,
    ));
    let ghes = test_data::ghes();
    let on_ghes = QueryConfig {
        id: QueryId::from_u128(0x61),
        host_id: Some(ghes.id),
        ..test_data::query()
    };
    let mut service = polling_service(transport.clone(), runner.clone(), Box::new(|| at(START)));

    block_on(service.tick(
        &[test_data::query(), on_ghes],
        &[GitHubHost::dot_com(), ghes.clone()],
    ));

    let mut urls: Vec<_> = transport
        .requests()
        .iter()
        .map(|request| request.url.host_str().unwrap().to_owned())
        .collect();
    urls.sort();
    assert_eq!(urls, ["api.github.com", "ghes.example.com"]);
    let mut hostnames: Vec<_> = runner
        .calls()
        .iter()
        .map(|call| call.arguments.last().cloned().unwrap())
        .collect();
    hostnames.sort();
    assert_eq!(hostnames, ["ghes.example.com", "github.com"]);
}

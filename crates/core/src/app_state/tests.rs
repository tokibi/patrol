use proptest::prelude::*;

use super::*;
use crate::ids::TimelineEventId;
use crate::kv_store::MemoryStore;
use crate::models::{CiState, ReviewDecision};
use crate::test_data::{self, at};
use crate::test_support as td;

fn visible() -> ChannelConfig {
    ChannelConfig {
        symbol_name: "eye".to_owned(),
        shows_in_menu_bar: true,
        notify_on_ci_change: true,
        ..td::channel(0x0A, "レビュー")
    }
}

fn hidden() -> ChannelConfig {
    ChannelConfig {
        shows_in_menu_bar: false,
        notify_on_ci_change: false,
        ..td::channel(0x0B, "通知のみ")
    }
}

fn sec_a() -> QueryConfig {
    td::query_with(0x0A, "レビュー依頼", visible().id)
}

fn sec_b() -> QueryConfig {
    td::query_with(0x0B, "メンション", visible().id)
}

fn sec_c() -> QueryConfig {
    td::query_with(0x0C, "通知のみ側", hidden().id)
}

/// 通知なしチャンネル(表示OFF・通知OFF)所属のクエリ。旧・未所属の移行先の代表
fn muted_query() -> QueryConfig {
    td::query_with(0x0D, "アプリ内のみ", ChannelConfig::MUTED_CHANNEL_ID)
}

fn new_state() -> AppState {
    AppState::new(Arc::new(MemoryStore::new()))
}

/// 同じ保存先を共有する2つの `AppState`(起動間の保持の確認用)を作る
fn shared_store() -> Arc<MemoryStore> {
    Arc::new(MemoryStore::new())
}

fn timeline_event(
    id: u128,
    query_id: Option<QueryId>,
    seconds: i64,
    number: Option<i64>,
    archived_at: Option<DateTime<Utc>>,
) -> TimelineEvent {
    TimelineEvent {
        id: TimelineEventId::from_u128(0xEEEE_EEEE_0000_4000_8000_0000_0000_0000 + id),
        occurred_at: at(seconds),
        kind: TimelineEventKind::NewMatch,
        query_id,
        title: "t".to_owned(),
        repository: "o/r".to_owned(),
        number,
        url: test_data::url("https://github.com/o/r/pull/1"),
        reason: None,
        comment_author: None,
        comment_excerpt: None,
        approved_by: None,
        failed_check_count: None,
        archived_at,
    }
}

fn event(id: u128, query_id: QueryId) -> TimelineEvent {
    timeline_event(id, Some(query_id), 1_800_000_000, Some(1), None)
}

#[test]
fn initial_state_is_setting_up_with_zero_counts() {
    let state = new_state();

    assert_eq!(state.status, AppStatus::SettingUp);
    assert_eq!(state.snapshot, None);
    assert_eq!(state.badge_segments(), vec![]);
    assert!(!state.has_ci_failure());
}

#[test]
fn badge_segments_count_unique_items_across_channel_filters() {
    let mut state = new_state();
    state.channels = vec![visible(), hidden(), ChannelConfig::muted_channel()];
    state.configs = vec![sec_a(), sec_b(), sec_c(), muted_query()];
    state.snapshot = Some(td::snapshot(vec![
        td::query_snapshot(sec_a().id, vec![td::pr_item("A"), td::issue_item("B")]),
        td::query_snapshot(sec_b().id, vec![td::pr_item("A"), td::pr_item("C")]),
        td::query_snapshot(sec_c().id, vec![td::pr_item("X")]),
        td::query_snapshot(muted_query().id, vec![td::pr_item("Y")]),
    ]));

    assert_eq!(
        state.badge_segments(),
        vec![BadgeSegment {
            channel_id: visible().id,
            symbol_name: "eye".to_owned(),
            count: 3
        }],
        "表示オンのチャンネルだけが並び、件数は所属クエリ横断のユニーク数(A,B,C)。通知なしチャンネルは表示OFFなので出ない"
    );
}

#[test]
fn badge_segments_show_visible_channels_with_zero_count() {
    let empty = ChannelConfig {
        symbol_name: "tray".to_owned(),
        shows_in_menu_bar: true,
        ..td::channel(0x0E, "空")
    };
    let mut state = new_state();
    state.channels = vec![visible(), empty.clone()];
    state.configs = vec![sec_a()];
    state.snapshot = Some(td::snapshot(vec![td::query_snapshot(sec_a().id, vec![])]));

    assert_eq!(
        state.badge_segments(),
        vec![
            BadgeSegment {
                channel_id: visible().id,
                symbol_name: "eye".to_owned(),
                count: 0
            },
            BadgeSegment {
                channel_id: empty.id,
                symbol_name: "tray".to_owned(),
                count: 0
            },
        ],
        "0件・所属クエリなしでも表示オンのチャンネルはセグメントに出る"
    );
}

// MARK: - チャンネル選択とスコープ(Phase 17)

#[test]
fn set_selected_channel_persists_and_restores_across_instances() {
    let store = shared_store();
    let mut state = AppState::new(store.clone());
    state.channels = vec![visible(), ChannelConfig::default_channel()];

    state.set_selected_channel(Some(visible().id));

    assert_eq!(state.selected_channel_id(), Some(visible().id));
    assert_eq!(
        AppState::new(store).selected_channel_id(),
        Some(visible().id),
        "選択は起動間で保持される"
    );
}

#[test]
fn query_collapse_state_survives_channel_switches() {
    let mut state = new_state();
    state.channels = vec![visible(), hidden()];
    state.configs = vec![sec_a(), sec_c()];
    state.set_selected_channel(Some(visible().id));

    state.toggle_query_collapsed(sec_a().id);
    state.set_selected_channel(Some(hidden().id));
    state.set_selected_channel(Some(visible().id));

    assert!(
        state.is_query_collapsed(sec_a().id),
        "元のチャンネルへ戻ってもクエリの閉状態を保つ"
    );
    assert!(
        !state.is_query_collapsed(sec_c().id),
        "別チャンネルのクエリには影響しない"
    );
}

#[test]
fn query_collapse_state_persists_and_restores_across_instances() {
    let store = shared_store();
    let mut state = AppState::new(store.clone());

    state.toggle_query_collapsed(sec_a().id);

    let mut restored = AppState::new(store.clone());
    assert!(
        restored.is_query_collapsed(sec_a().id),
        "クエリの閉状態は起動間でも保持される"
    );

    restored.expand_query(sec_a().id);
    assert!(
        !AppState::new(store).is_query_collapsed(sec_a().id),
        "開状態への変更も保存される"
    );
}

#[test]
fn set_selected_channel_falls_back_to_first_for_unknown_or_nil_id() {
    let mut state = new_state();
    state.channels = vec![visible(), ChannelConfig::default_channel()];

    state.set_selected_channel(Some(td::channel(0x99, "存在しない").id));
    assert_eq!(
        state.selected_channel_id(),
        Some(visible().id),
        "存在しないIDは先頭チャンネルへ寄せる"
    );

    state.set_selected_channel(Some(ChannelConfig::default_channel().id));
    state.set_selected_channel(None);
    assert_eq!(
        state.selected_channel_id(),
        Some(visible().id),
        "nilも先頭チャンネル扱い"
    );
}

#[test]
fn set_selected_channel_clears_selection_when_no_channels() {
    let store = shared_store();
    let mut state = AppState::new(store.clone());
    state.channels = vec![visible()];
    state.set_selected_channel(Some(visible().id));

    state.channels = vec![]; // 全チャンネルが削除された
    state.set_selected_channel(Some(visible().id));

    assert_eq!(
        state.selected_channel_id(),
        None,
        "チャンネル0件では未選択に戻す"
    );
    assert_eq!(
        AppState::new(store).selected_channel_id(),
        None,
        "未選択も起動間で保持される"
    );
}

#[test]
fn effective_selected_channel_id_falls_back_when_selection_was_deleted() {
    let mut state = new_state();
    state.channels = vec![visible(), ChannelConfig::default_channel()];
    state.set_selected_channel(Some(visible().id));

    state.channels = vec![ChannelConfig::default_channel()]; // 選択中チャンネルが削除された

    assert_eq!(
        state.effective_selected_channel_id(),
        ChannelConfig::DEFAULT_CHANNEL_ID
    );
}

#[test]
fn effective_selected_channel_id_is_first_when_nothing_selected() {
    let mut state = new_state();
    state.channels = vec![visible(), ChannelConfig::default_channel()];

    assert_eq!(
        state.effective_selected_channel_id(),
        visible().id,
        "未選択は先頭チャンネルに読み替える"
    );
}

#[test]
fn effective_selected_channel_id_matches_no_channel_when_channels_empty() {
    let state = new_state();

    // 0件では番兵idが返り、どのチャンネル照合・クエリ絞り込みにも一致しない
    assert_eq!(
        state.effective_selected_channel_id(),
        ChannelConfig::DEFAULT_CHANNEL_ID
    );
    assert_eq!(
        state.query_configs_in_channel(state.effective_selected_channel_id()),
        vec![]
    );
}

#[test]
fn filter_configs_in_channel_preserves_stored_order() {
    let mut state = new_state();
    // secA/secB = visibleチャンネル、secC = hiddenチャンネル
    state.configs = vec![sec_a(), sec_c(), sec_b()];

    assert_eq!(
        state.query_configs_in_channel(visible().id),
        vec![sec_a(), sec_b()]
    );
    assert_eq!(state.query_configs_in_channel(hidden().id), vec![sec_c()]);
    assert_eq!(
        state.query_configs_in_channel(td::channel(0x99, "x").id),
        vec![]
    );
}

#[test]
fn timeline_events_in_channel_resolve_via_current_query_channel() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_c()];
    let in_a = event(1, sec_a().id);
    let in_b = event(2, sec_c().id);
    let legacy = timeline_event(4, None, 1_800_000_000, Some(1), None); // クエリ紐付け導入前の旧データ
    state.timeline_events = vec![in_a.clone(), in_b.clone(), legacy];

    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), None),
        vec![in_a],
        "クエリの現在の所属チャンネルで解決する。queryIDなしの旧データは出さない"
    );
    assert_eq!(
        state.timeline_events_in_channel(Some(hidden().id), None),
        vec![in_b]
    );
}

#[test]
fn timeline_events_in_channel_can_filter_unread_and_archived() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_c()];
    let unread = event(1, sec_a().id);
    let archived = timeline_event(
        2,
        Some(sec_a().id),
        1_800_000_000,
        Some(1),
        Some(at(1_800_000_100)),
    );
    let other_channel = event(3, sec_c().id);
    state.timeline_events = vec![unread.clone(), archived.clone(), other_channel];

    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), Some(false)),
        vec![unread.clone()]
    );
    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), Some(true)),
        vec![archived.clone()]
    );
    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), None),
        vec![unread, archived],
        "archived未指定は両方を返す"
    );
}

#[test]
fn timeline_events_follow_query_channel_move() {
    let mut state = new_state();
    state.configs = vec![sec_a()];
    let moved_event = event(1, sec_a().id);
    state.timeline_events = vec![moved_event.clone()];
    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), None),
        vec![moved_event.clone()]
    );

    state.configs = vec![QueryConfig {
        channel_id: hidden().id, // クエリをチャンネル移動
        ..sec_a()
    }];

    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), None),
        vec![],
        "移動元からは消える"
    );
    assert_eq!(
        state.timeline_events_in_channel(Some(hidden().id), None),
        vec![moved_event],
        "過去のイベントも移動先へ付いていく"
    );
}

#[test]
fn timeline_events_hidden_when_query_deleted() {
    let mut state = new_state();
    state.configs = vec![sec_a()];
    state.timeline_events = vec![event(1, sec_a().id)];

    state.configs = vec![]; // クエリ削除

    assert_eq!(
        state.timeline_events_in_channel(Some(visible().id), None),
        vec![],
        "削除済みクエリのイベントは出さない"
    );
}

#[test]
fn timeline_events_in_channel_nil_falls_back_to_default_channel() {
    let mut state = new_state();
    let default_query = td::query_with(0x0E, "デフォルト側", ChannelConfig::DEFAULT_CHANNEL_ID);
    state.configs = vec![default_query.clone(), sec_a()];
    let in_default = event(5, default_query.id);
    let in_a = event(6, sec_a().id);
    state.timeline_events = vec![in_default.clone(), in_a];

    assert_eq!(
        state.timeline_events_in_channel(None, None),
        vec![in_default]
    );
}

#[test]
fn timeline_entries_collapse_same_detection_across_queries() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_b()]; // どちらもvisibleチャンネル所属
    let by_a = event(1, sec_a().id);
    let by_b = event(2, sec_b().id); // 同時刻・同種・同一アイテム
    state.timeline_events = vec![by_a.clone(), by_b];

    let entries = state.timeline_entries(Some(visible().id), None);

    assert_eq!(entries.len(), 1, "同じ検知は1行に畳む");
    assert_eq!(entries[0].event, by_a, "保存順の先頭が代表になる");
    assert_eq!(
        entries[0].query_names,
        vec!["レビュー依頼".to_owned(), "メンション".to_owned()],
        "拾ったクエリの現在名を併記する"
    );
    assert_eq!(entries[0].id(), by_a.id);
}

#[test]
fn timeline_entries_keep_separate_detections() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_b()];
    let first = timeline_event(1, Some(sec_a().id), 100, Some(1), None);
    let later_same_item = timeline_event(2, Some(sec_b().id), 200, Some(1), None); // 別時刻=別の出来事
    let other_item = timeline_event(3, Some(sec_b().id), 100, Some(9), None); // 同時刻でも別アイテム
    state.timeline_events = vec![later_same_item, other_item, first];

    let entries = state.timeline_entries(Some(visible().id), None);

    assert_eq!(entries.len(), 3, "時刻かアイテムが違えば畳まない");
    let names: Vec<Vec<String>> = entries
        .iter()
        .map(|entry| entry.query_names.clone())
        .collect();
    assert_eq!(
        names,
        vec![
            vec!["メンション".to_owned()],
            vec!["メンション".to_owned()],
            vec!["レビュー依頼".to_owned()]
        ]
    );
}

#[test]
fn timeline_entries_merge_duplicate_query_names() {
    let mut state = new_state();
    let same_name = td::query_with(0x0F, &sec_a().name, visible().id);
    state.configs = vec![sec_a(), same_name.clone()];
    state.timeline_events = vec![event(1, sec_a().id), event(2, same_name.id)];

    let entries = state.timeline_entries(Some(visible().id), None);

    assert_eq!(
        entries[0].query_names,
        vec![sec_a().name],
        "同名クエリの併記は1つにまとめる"
    );
}

#[test]
fn timeline_entries_do_not_merge_different_comments() {
    // コメントの投稿者・抜粋が違えば、同時刻・同一アイテムでも別の出来事として畳まない
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_b()];
    let mut by_alice = event(1, sec_a().id);
    by_alice.comment_author = Some("alice".to_owned());
    let mut by_bob = event(2, sec_b().id);
    by_bob.comment_author = Some("bob".to_owned());
    let mut other_excerpt = event(3, sec_b().id);
    other_excerpt.comment_author = Some("alice".to_owned());
    other_excerpt.comment_excerpt = Some("別の内容".to_owned());
    state.timeline_events = vec![by_alice, by_bob, other_excerpt];

    assert_eq!(state.timeline_entries(Some(visible().id), None).len(), 3);
}

#[test]
fn has_ci_failure_looks_only_at_ci_notifying_channels() {
    let mut state = new_state();
    state.channels = vec![visible(), hidden(), ChannelConfig::muted_channel()];
    state.configs = vec![sec_a(), sec_c(), muted_query()];
    let failing = |id: &str| {
        WorkItem::PullRequest(Box::new(td::pr_with(
            id,
            CiState::Failure,
            ReviewDecision::None,
        )))
    };

    state.snapshot = Some(td::snapshot(vec![td::query_snapshot(
        sec_c().id,
        vec![failing("C")],
    )]));
    assert!(
        !state.has_ci_failure(),
        "CI通知OFFのチャンネルの失敗は警告しない"
    );

    state.snapshot = Some(td::snapshot(vec![td::query_snapshot(
        muted_query().id,
        vec![failing("D")],
    )]));
    assert!(
        !state.has_ci_failure(),
        "通知なしチャンネル(CI通知OFF)所属クエリの失敗は警告しない"
    );

    state.snapshot = Some(td::snapshot(vec![td::query_snapshot(
        sec_a().id,
        vec![failing("A")],
    )]));
    assert!(
        state.has_ci_failure(),
        "CI通知ONのチャンネルに所属するクエリの失敗で警告する"
    );
}

#[test]
fn has_ci_failure_ignores_issues_and_passing_pull_requests() {
    let mut state = new_state();
    state.channels = vec![visible()];
    state.configs = vec![sec_a()];
    state.snapshot = Some(td::snapshot(vec![td::query_snapshot(
        sec_a().id,
        vec![
            td::issue_item("I"),
            WorkItem::PullRequest(Box::new(td::pr_with(
                "P",
                CiState::Success,
                ReviewDecision::None,
            ))),
        ],
    )]));

    assert!(!state.has_ci_failure());
}

// MARK: - 保存形式

#[test]
fn saved_values_use_the_swift_user_defaults_shapes() {
    let store = shared_store();
    let mut state = AppState::new(store.clone());
    state.channels = vec![visible()];
    state.set_selected_channel(Some(visible().id));
    state.toggle_query_collapsed(sec_b().id);
    state.toggle_query_collapsed(sec_a().id);

    // 文字列はJSONの文字列、文字列配列はJSONの配列(要素は大文字のuuidString、昇順)
    assert_eq!(
        store.get("selectedChannelID").as_deref(),
        Some("\"CCCCCCCC-0000-4000-8000-00000000000A\"")
    );
    assert_eq!(
        store.get("collapsedSections").as_deref(),
        Some("[\"00000000-0000-0000-0000-00000000000A\",\"00000000-0000-0000-0000-00000000000B\"]")
    );
}

#[test]
fn restores_swift_saved_values_and_ignores_garbage() {
    let store = shared_store();
    store.set(
        "collapsedSections",
        "[\"00000000-0000-0000-0000-00000000000a\",\"not a uuid\"]",
    );
    store.set(
        "selectedChannelID",
        "\"cccccccc-0000-4000-8000-00000000000a\"",
    );

    let state = AppState::new(store.clone());

    assert!(
        state.is_query_collapsed(sec_a().id),
        "小文字のUUIDも読む。UUIDでない要素は捨てる"
    );
    assert_eq!(state.selected_channel_id(), Some(visible().id));

    store.set("collapsedSections", "{}");
    store.set("selectedChannelID", "12");
    let broken = AppState::new(store);
    assert!(!broken.is_query_collapsed(sec_a().id));
    assert_eq!(broken.selected_channel_id(), None);
}

#[test]
fn expanding_a_query_that_is_not_collapsed_does_not_write() {
    let store = shared_store();
    let mut state = AppState::new(store.clone());

    state.expand_query(sec_a().id);

    assert_eq!(store.get("collapsedSections"), None);
}

fn channels_from(ids: &[u8]) -> Vec<ChannelConfig> {
    let mut seen = HashSet::new();
    ids.iter()
        .filter(|id| seen.insert(**id))
        .map(|id| td::channel(u128::from(*id) + 0x100, "c"))
        .collect()
}

proptest! {
    /// 選択は、チャンネルが存在すればそのどれか、存在しなければ未選択になる。
    /// 実効チャンネルは、チャンネルが存在すればそのどれか
    #[test]
    fn selection_always_resolves_to_an_existing_channel(
        ids in proptest::collection::vec(0_u8..6, 0..6),
        requested in proptest::option::of(0_u8..8),
    ) {
        let mut state = new_state();
        state.channels = channels_from(&ids);
        let request = requested.map(|id| td::channel(u128::from(id) + 0x100, "c").id);

        state.set_selected_channel(request);

        let existing: Vec<ChannelId> = state.channels.iter().map(|channel| channel.id).collect();
        match state.selected_channel_id() {
            Some(selected) => prop_assert!(existing.contains(&selected)),
            None => prop_assert!(existing.is_empty()),
        }
        if existing.is_empty() {
            prop_assert_eq!(state.effective_selected_channel_id(), ChannelConfig::DEFAULT_CHANNEL_ID);
        } else {
            prop_assert!(existing.contains(&state.effective_selected_channel_id()));
        }
        if let Some(request) = request.filter(|request| existing.contains(request)) {
            prop_assert_eq!(state.selected_channel_id(), Some(request));
        }
    }

    /// 開閉の切り替えを何度行っても、保存と復元で同じ状態になる
    #[test]
    fn collapse_state_round_trips_through_the_store(toggles in proptest::collection::vec(0_u8..5, 0..20)) {
        let store = shared_store();
        let mut state = AppState::new(store.clone());
        for toggle in &toggles {
            state.toggle_query_collapsed(QueryId::from_u128(u128::from(*toggle)));
        }

        let restored = AppState::new(store);

        for id in 0_u8..5 {
            let id = QueryId::from_u128(u128::from(id));
            prop_assert_eq!(restored.is_query_collapsed(id), state.is_query_collapsed(id));
        }
    }
}

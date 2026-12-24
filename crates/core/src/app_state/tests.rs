use proptest::prelude::*;

use super::*;
use crate::ids::TimelineEventId;
use crate::kv_store::MemoryStore;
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

/// A query in a no-notification channel (display OFF, notifications OFF). A representative migration target for the old "unassigned"
fn muted_query() -> QueryConfig {
    td::query_with(0x0D, "アプリ内のみ", ChannelConfig::MUTED_CHANNEL_ID)
}

fn new_state() -> AppState {
    AppState::new(Arc::new(MemoryStore::new()))
}

/// Creates two `AppState`s that share the same store (to check persistence across launches)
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
}

#[test]
fn badge_segments_count_unique_items_across_channel_filters() {
    let mut state = new_state();
    state.channels = vec![
        visible(),
        hidden(),
        ChannelConfig::muted_channel(&crate::test_support::ja_names()),
    ];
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

// MARK: - Channel selection and scope (Phase 17)

fn third() -> ChannelConfig {
    td::channel(0x0C, "3つ目")
}

/// A state with three channels, in the order `visible`, `hidden`, `third`
fn three_channel_state(store: &Arc<MemoryStore>) -> AppState {
    let mut state = AppState::new(store.clone());
    state.channels = vec![visible(), hidden(), third()];
    state
}

#[test]
fn the_first_channel_is_displayed_when_nothing_is_stored() {
    let state = three_channel_state(&shared_store());

    assert_eq!(state.displayed_channel_ids(), [visible().id]);
}

#[test]
fn no_channel_is_displayed_when_there_are_no_channels() {
    let state = new_state();

    assert_eq!(state.displayed_channel_ids(), Vec::<ChannelId>::new());
}

#[test]
fn showing_only_one_channel_persists_and_restores_across_instances() {
    let store = shared_store();
    let mut state = three_channel_state(&store);
    state.toggle_displayed_channel(third().id);

    state.show_only_channel(hidden().id);

    assert_eq!(state.displayed_channel_ids(), [hidden().id]);
    assert_eq!(
        three_channel_state(&store).displayed_channel_ids(),
        [hidden().id]
    );
}

#[test]
fn toggled_channels_are_kept_in_channel_order_across_instances() {
    let store = shared_store();
    let mut state = three_channel_state(&store);
    state.show_only_channel(third().id);

    state.toggle_displayed_channel(visible().id);
    state.toggle_displayed_channel(hidden().id);

    let all = [visible().id, hidden().id, third().id];
    assert_eq!(state.displayed_channel_ids(), all);
    assert_eq!(three_channel_state(&store).displayed_channel_ids(), all);
}

#[test]
fn toggling_a_displayed_channel_removes_it() {
    let mut state = three_channel_state(&shared_store());
    state.toggle_displayed_channel(hidden().id);

    state.toggle_displayed_channel(visible().id);

    assert_eq!(state.displayed_channel_ids(), [hidden().id]);
}

#[test]
fn toggling_the_only_displayed_channel_keeps_it() {
    let mut state = three_channel_state(&shared_store());
    state.show_only_channel(hidden().id);

    state.toggle_displayed_channel(hidden().id);

    assert_eq!(state.displayed_channel_ids(), [hidden().id]);
}

#[test]
fn toggling_an_unknown_channel_changes_nothing() {
    let store = shared_store();
    let mut state = three_channel_state(&store);

    state.toggle_displayed_channel(td::channel(0x99, "存在しない").id);

    assert_eq!(state.displayed_channel_ids(), [visible().id]);
    assert_eq!(store.get("selectedChannelID"), None);
}

#[test]
fn query_collapse_state_survives_channel_switches() {
    let mut state = new_state();
    state.channels = vec![visible(), hidden()];
    state.configs = vec![sec_a(), sec_c()];
    state.show_only_channel(visible().id);

    state.toggle_query_collapsed(sec_a().id);
    state.show_only_channel(hidden().id);
    state.show_only_channel(visible().id);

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
fn showing_an_unknown_channel_shows_the_first_one() {
    let mut state = three_channel_state(&shared_store());
    state.show_only_channel(third().id);

    state.show_only_channel(td::channel(0x99, "存在しない").id);

    assert_eq!(state.displayed_channel_ids(), [visible().id]);
}

#[test]
fn showing_a_channel_when_there_are_none_stores_no_selection() {
    let store = shared_store();
    let mut state = three_channel_state(&store);
    state.show_only_channel(hidden().id);

    state.channels = vec![]; // All channels are deleted
    state.show_only_channel(hidden().id);

    assert_eq!(state.displayed_channel_ids(), Vec::<ChannelId>::new());
    assert_eq!(store.get("selectedChannelID").as_deref(), Some("null"));
    assert_eq!(
        three_channel_state(&store).displayed_channel_ids(),
        [visible().id]
    );
}

#[test]
fn a_deleted_channel_drops_out_of_the_displayed_set() {
    let mut state = three_channel_state(&shared_store());
    state.show_only_channel(hidden().id);
    state.toggle_displayed_channel(third().id);

    state.channels = vec![visible(), third()];

    assert_eq!(state.displayed_channel_ids(), [third().id]);
}

#[test]
fn the_first_channel_is_displayed_when_every_displayed_one_was_deleted() {
    let mut state = three_channel_state(&shared_store());
    state.show_only_channel(third().id);

    state.channels = vec![hidden(), visible()];

    assert_eq!(state.displayed_channel_ids(), [hidden().id]);
}

#[test]
fn toggling_forgets_the_deleted_channels() {
    let mut state = three_channel_state(&shared_store());
    state.show_only_channel(hidden().id);
    state.toggle_displayed_channel(third().id);
    state.channels = vec![visible(), third()];

    state.toggle_displayed_channel(visible().id);
    state.channels = vec![visible(), hidden(), third()];

    assert_eq!(state.displayed_channel_ids(), [visible().id, third().id]);
}

#[test]
fn filter_configs_in_channel_preserves_stored_order() {
    let mut state = new_state();
    // secA/secB = visible channels, secC = hidden channel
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
fn timeline_events_in_channels_resolve_via_current_query_channel() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_c()];
    let in_a = event(1, sec_a().id);
    let in_b = event(2, sec_c().id);
    let legacy = timeline_event(4, None, 1_800_000_000, Some(1), None); // Old data from before queries were linked to channels
    state.timeline_events = vec![in_a.clone(), in_b.clone(), legacy];

    assert_eq!(
        state.timeline_events_in_channels(&[visible().id], None),
        vec![in_a],
        "クエリの現在の所属チャンネルで解決する。queryIDなしの旧データは出さない"
    );
    assert_eq!(
        state.timeline_events_in_channels(&[hidden().id], None),
        vec![in_b]
    );
}

#[test]
fn timeline_events_in_channels_can_filter_unread_and_archived() {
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
        state.timeline_events_in_channels(&[visible().id], Some(false)),
        vec![unread.clone()]
    );
    assert_eq!(
        state.timeline_events_in_channels(&[visible().id], Some(true)),
        vec![archived.clone()]
    );
    assert_eq!(
        state.timeline_events_in_channels(&[visible().id], None),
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
        state.timeline_events_in_channels(&[visible().id], None),
        vec![moved_event.clone()]
    );

    state.configs = vec![QueryConfig {
        channel_id: hidden().id, // Moves a query to another channel
        ..sec_a()
    }];

    assert_eq!(
        state.timeline_events_in_channels(&[visible().id], None),
        vec![],
        "移動元からは消える"
    );
    assert_eq!(
        state.timeline_events_in_channels(&[hidden().id], None),
        vec![moved_event],
        "過去のイベントも移動先へ付いていく"
    );
}

#[test]
fn timeline_events_hidden_when_query_deleted() {
    let mut state = new_state();
    state.configs = vec![sec_a()];
    state.timeline_events = vec![event(1, sec_a().id)];

    state.configs = vec![]; // Deletes a query

    assert_eq!(
        state.timeline_events_in_channels(&[visible().id], None),
        vec![],
        "削除済みクエリのイベントは出さない"
    );
}

#[test]
fn timeline_events_in_channels_cover_every_given_channel() {
    let mut state = new_state();
    let other_query = td::query_with(0x0E, "3つ目のクエリ", third().id);
    state.configs = vec![sec_a(), sec_c(), other_query.clone()];
    let in_a = event(1, sec_a().id);
    let in_c = event(2, sec_c().id);
    state.timeline_events = vec![in_a.clone(), in_c.clone(), event(3, other_query.id)];

    assert_eq!(
        state.timeline_events_in_channels(&[visible().id, hidden().id], None),
        vec![in_a, in_c]
    );
}

#[test]
fn timeline_entries_collapse_same_detection_across_channels() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_c()];
    state.timeline_events = vec![event(1, sec_a().id), event(2, sec_c().id)];

    let entries = state.timeline_entries_in_channels(&[visible().id, hidden().id], None);

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].query_names, vec![sec_a().name, sec_c().name]);
}

#[test]
fn timeline_entries_collapse_same_detection_across_queries() {
    let mut state = new_state();
    state.configs = vec![sec_a(), sec_b()]; // Both belong to a visible channel
    let by_a = event(1, sec_a().id);
    let by_b = event(2, sec_b().id); // Same time, same kind, same item
    state.timeline_events = vec![by_a.clone(), by_b];

    let entries = state.timeline_entries_in_channels(&[visible().id], None);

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
    let later_same_item = timeline_event(2, Some(sec_b().id), 200, Some(1), None); // Different time = different event
    let other_item = timeline_event(3, Some(sec_b().id), 100, Some(9), None); // Different item at the same time
    state.timeline_events = vec![later_same_item, other_item, first];

    let entries = state.timeline_entries_in_channels(&[visible().id], None);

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

    let entries = state.timeline_entries_in_channels(&[visible().id], None);

    assert_eq!(
        entries[0].query_names,
        vec![sec_a().name],
        "同名クエリの併記は1つにまとめる"
    );
}

#[test]
fn timeline_entries_do_not_merge_different_comments() {
    // If the comment author or excerpt differs, the events are separate and not folded, even at the same time for the same item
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

    assert_eq!(
        state
            .timeline_entries_in_channels(&[visible().id], None)
            .len(),
        3
    );
}

// MARK: - Storage format

#[test]
fn saved_values_use_the_swift_user_defaults_shapes() {
    let store = shared_store();
    let mut state = AppState::new(store.clone());
    state.channels = vec![visible()];
    state.show_only_channel(visible().id);
    state.toggle_query_collapsed(sec_b().id);
    state.toggle_query_collapsed(sec_a().id);

    // A string is a JSON string, and a string array is a JSON array (elements are uppercase uuidString, ascending)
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

    let mut state = AppState::new(store.clone());
    state.channels = vec![hidden(), visible()];

    assert!(
        state.is_query_collapsed(sec_a().id),
        "小文字のUUIDも読む。UUIDでない要素は捨てる"
    );
    assert_eq!(state.displayed_channel_ids(), [visible().id]);

    store.set("collapsedSections", "{}");
    assert!(!AppState::new(store).is_query_collapsed(sec_a().id));
}

/// The displayed channels that a launch reads from `stored`, with the channels `hidden`, `visible`, `third`
fn displayed_from(stored: &str) -> Vec<ChannelId> {
    let store = shared_store();
    store.set("selectedChannelID", stored);
    let mut state = AppState::new(store);
    state.channels = vec![hidden(), visible(), third()];
    state.displayed_channel_ids()
}

#[test]
fn one_displayed_channel_is_stored_as_a_string_and_several_as_an_array() {
    let store = shared_store();
    let mut state = three_channel_state(&store);

    state.show_only_channel(third().id);
    assert_eq!(
        store.get("selectedChannelID").as_deref(),
        Some("\"CCCCCCCC-0000-4000-8000-00000000000C\"")
    );

    state.toggle_displayed_channel(visible().id);
    assert_eq!(
        store.get("selectedChannelID").as_deref(),
        Some("[\"CCCCCCCC-0000-4000-8000-00000000000A\",\"CCCCCCCC-0000-4000-8000-00000000000C\"]")
    );
}

#[test]
fn a_stored_array_skips_the_ids_it_cannot_parse() {
    assert_eq!(
        displayed_from(
            "[\"cccccccc-0000-4000-8000-00000000000c\",\"not a uuid\",\"cccccccc-0000-4000-8000-00000000000a\"]"
        ),
        [visible().id, third().id]
    );
}

#[test]
fn a_broken_or_null_stored_selection_is_treated_as_not_stored() {
    for stored in [
        "12",
        "{}",
        "null",
        "\"not a uuid\"",
        "[1,\"cccccccc-0000-4000-8000-00000000000a\"]",
        "[",
    ] {
        assert_eq!(displayed_from(stored), [hidden().id], "{stored}");
    }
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

#[derive(Debug, Clone)]
enum Operation {
    ShowOnly(u8),
    Toggle(u8),
    /// Replaces the channel definitions (adding, deleting and reordering channels)
    ReplaceChannels(Vec<u8>),
}

fn operation() -> impl Strategy<Value = Operation> {
    prop_oneof![
        (0_u8..8).prop_map(Operation::ShowOnly),
        (0_u8..8).prop_map(Operation::Toggle),
        proptest::collection::vec(0_u8..6, 0..6).prop_map(Operation::ReplaceChannels),
    ]
}

fn channel_id(value: u8) -> ChannelId {
    td::channel(u128::from(value) + 0x100, "c").id
}

proptest! {
    /// Whatever the operations, the displayed channels are existing ones in channel order, without duplicates,
    /// and at least one if any channel exists. Restoring from the store gives the same channels
    #[test]
    fn the_displayed_channels_stay_valid(
        ids in proptest::collection::vec(0_u8..6, 0..6),
        operations in proptest::collection::vec(operation(), 0..20),
    ) {
        let store = shared_store();
        let mut state = AppState::new(store.clone());
        state.channels = channels_from(&ids);
        let mut stored_after_last = false;

        for operation in operations {
            let before = state.displayed_channel_ids();
            let exists = |state: &AppState, id| state.channels.iter().any(|c| c.id == id);
            match operation {
                Operation::ShowOnly(value) => {
                    let id = channel_id(value);
                    let expected = if exists(&state, id) {
                        vec![id]
                    } else {
                        state.channels.first().map(|c| c.id).into_iter().collect()
                    };
                    state.show_only_channel(id);
                    prop_assert_eq!(state.displayed_channel_ids(), expected);
                    stored_after_last = true;
                }
                Operation::Toggle(value) => {
                    let id = channel_id(value);
                    let known = exists(&state, id);
                    state.toggle_displayed_channel(id);
                    let after = state.displayed_channel_ids();
                    if !known || before == [id] {
                        prop_assert_eq!(&after, &before);
                    } else {
                        prop_assert_eq!(after.contains(&id), !before.contains(&id));
                        prop_assert!(before.iter().all(|other| *other == id || after.contains(other)));
                        prop_assert!(after.iter().all(|other| *other == id || before.contains(other)));
                        stored_after_last = true;
                    }
                }
                Operation::ReplaceChannels(ids) => {
                    state.channels = channels_from(&ids);
                    stored_after_last = false;
                }
            }
            let displayed = state.displayed_channel_ids();
            let in_order: Vec<ChannelId> = state
                .channels
                .iter()
                .map(|channel| channel.id)
                .filter(|id| displayed.contains(id))
                .collect();
            prop_assert_eq!(&displayed, &in_order);
            prop_assert_eq!(displayed.is_empty(), state.channels.is_empty());
        }

        if stored_after_last {
            let mut restored = AppState::new(store);
            restored.channels = state.channels.clone();
            prop_assert_eq!(restored.displayed_channel_ids(), state.displayed_channel_ids());
        }
    }

    /// However many times the toggle is done, saving and restoring give the same state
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

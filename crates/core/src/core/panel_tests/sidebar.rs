use super::*;
use crate::channels::ChannelConfig;
use crate::ids::QueryId;
use crate::models::{HostErrorKind, HostIssue};
use crate::panel_state::JumpTarget;
use crate::sidebar_tree::{QueryDropTarget, SidebarGroup};
use crate::test_support as td;
use crate::view_state::{DialogView, FeedBody};

fn group_of(channel: &ChannelConfig) -> SidebarGroup {
    SidebarGroup::Channel {
        channel_id: channel.id,
    }
}

/// 2 queries in `仕事`, 1 query in `静か`
fn three_query_fixture() -> Fixture {
    let store = Arc::new(MemoryStore::new());
    let second = td::query_with(0x13, "仕事の2つ目", work().id);
    seed(
        &store,
        &[work(), quiet()],
        &[work_query(), quiet_query(), second],
        &[GitHubHost::dot_com()],
    );
    new_core(&store)
}

fn query_ids(fixture: &Fixture, index: usize) -> Vec<u128> {
    group(fixture, index)
        .queries
        .iter()
        .map(|query| query.id.as_uuid().as_u128())
        .collect()
}

#[test]
fn sidebar_lists_the_channels_in_order_with_their_queries_in_saved_order() {
    let fixture = three_query_fixture();

    let sidebar = sidebar(&fixture);

    assert_eq!(sidebar.displayed_channel_ids, [work().id]);
    assert!(sidebar.can_add_query);
    assert!(!sidebar.settings_selected);
    assert_eq!(sidebar.groups.len(), 2);
    let first = &sidebar.groups[0];
    assert_eq!(first.group, group_of(&work()));
    let channel = first.channel.as_ref().unwrap();
    assert_eq!(
        (channel.name.as_str(), channel.symbol.as_str()),
        ("仕事", "briefcase")
    );
    assert!(first.selected);
    assert!(!first.collapsed);
    let names: Vec<_> = first
        .queries
        .iter()
        .map(|query| query.name.as_str())
        .collect();
    assert_eq!(names, ["仕事のクエリ", "仕事の2つ目"]);
    assert!(!sidebar.groups[1].selected);
}

#[test]
fn sidebar_query_rows_carry_the_item_count_and_the_host_issue_of_their_host() {
    let mut fixture = three_query_fixture();
    let mut snapshot = snapshot_of(&[(&work_query(), &["PR_1", "PR_2"])]);
    snapshot.host_issues = vec![HostIssue {
        host_id: GitHubHost::DOT_COM_ID,
        hostname: "github.com".to_owned(),
        kind: HostErrorKind::Network,
    }];
    fixture
        .core
        .finish_tick(TickOutcome::Updated(snapshot, Vec::new()));

    let rows = group(&fixture, 0).queries;

    assert_eq!(rows[0].count, 2);
    assert_eq!(rows[1].count, 0, "スナップショットにないクエリは0件");
    assert_eq!(rows[0].host_issue, Some(HostErrorKind::Network));
}

#[test]
fn a_host_issue_of_another_host_does_not_mark_the_row() {
    let mut fixture = three_query_fixture();
    let mut snapshot = snapshot_of(&[(&work_query(), &["PR_1"])]);
    snapshot.host_issues = vec![HostIssue {
        host_id: HostId::from_u128(0xAB),
        hostname: "ghes.example.com".to_owned(),
        kind: HostErrorKind::Auth,
    }];
    fixture
        .core
        .finish_tick(TickOutcome::Updated(snapshot, Vec::new()));

    assert_eq!(group(&fixture, 0).queries[0].host_issue, None);
}

#[test]
fn a_query_of_a_deleted_channel_goes_to_a_trailing_unaffiliated_group() {
    let store = Arc::new(MemoryStore::new());
    let orphan = td::query_with(0x14, "孤児", ChannelId::from_u128(0xDEAD));
    seed(
        &store,
        &[work()],
        &[work_query(), orphan],
        &[GitHubHost::dot_com()],
    );
    let fixture = new_core(&store);

    let sidebar = sidebar(&fixture);

    assert_eq!(sidebar.groups.len(), 2);
    let last = &sidebar.groups[1];
    assert_eq!(last.group, SidebarGroup::Unaffiliated);
    assert_eq!(last.channel, None);
    assert!(!last.selected);
    assert_eq!(last.queries[0].name, "孤児");
}

#[test]
fn with_no_channels_nothing_is_selected() {
    let store = Arc::new(MemoryStore::new());
    seed(&store, &[], &[], &[GitHubHost::dot_com()]);
    let fixture = new_core(&store);

    let sidebar = sidebar(&fixture);

    assert!(sidebar.displayed_channel_ids.is_empty());
    assert!(sidebar.groups.is_empty());
}

#[test]
fn can_add_query_turns_off_at_the_query_limit() {
    let store = Arc::new(MemoryStore::new());
    let queries: Vec<_> = (0..QueryConfig::MAX_QUERIES as u128)
        .map(|n| td::query_with(0x100 + n, "q", work().id))
        .collect();
    seed(&store, &[work()], &queries, &[GitHubHost::dot_com()]);
    let mut fixture = new_core(&store);
    assert!(!sidebar(&fixture).can_add_query);

    act(
        &mut fixture,
        Action::AddQuery {
            channel_id: work().id,
            name: "新しいクエリ".to_owned(),
        },
    );

    assert_eq!(
        QueryConfigStore::new(store)
            .load(&crate::test_support::ja_names())
            .len(),
        QueryConfig::MAX_QUERIES
    );
}

#[test]
fn selecting_a_channel_selects_its_group() {
    let mut fixture = three_query_fixture();

    act(
        &mut fixture,
        Action::SelectChannel {
            channel_id: quiet().id,
        },
    );

    let sidebar = sidebar(&fixture);
    assert_eq!(sidebar.displayed_channel_ids, [quiet().id]);
    assert_eq!(
        sidebar
            .groups
            .iter()
            .map(|g| g.selected)
            .collect::<Vec<_>>(),
        [false, true]
    );
}

fn toggle(fixture: &mut Fixture, channel: &ChannelConfig) {
    act(
        fixture,
        Action::ToggleChannel {
            channel_id: channel.id,
        },
    );
}

fn selected_groups(fixture: &Fixture) -> Vec<bool> {
    sidebar(fixture)
        .groups
        .iter()
        .map(|group| group.selected)
        .collect()
}

#[test]
fn toggling_a_channel_displays_it_along_with_the_others_and_is_persisted() {
    let mut fixture = three_query_fixture();

    toggle(&mut fixture, &quiet());

    assert_eq!(
        sidebar(&fixture).displayed_channel_ids,
        [work().id, quiet().id]
    );
    assert_eq!(selected_groups(&fixture), [true, true]);
    assert_eq!(
        new_core(&fixture.store)
            .core
            .view()
            .sidebar
            .displayed_channel_ids,
        [work().id, quiet().id]
    );

    toggle(&mut fixture, &work());
    assert_eq!(sidebar(&fixture).displayed_channel_ids, [quiet().id]);
    assert_eq!(selected_groups(&fixture), [false, true]);

    toggle(&mut fixture, &quiet());
    assert_eq!(
        sidebar(&fixture).displayed_channel_ids,
        [quiet().id],
        "the last one stays"
    );
}

#[test]
fn selecting_a_channel_row_shows_only_that_channel() {
    let mut fixture = three_query_fixture();
    toggle(&mut fixture, &quiet());

    act(
        &mut fixture,
        Action::SelectChannel {
            channel_id: quiet().id,
        },
    );

    assert_eq!(sidebar(&fixture).displayed_channel_ids, [quiet().id]);
}

#[test]
fn selecting_and_toggling_stay_on_the_settings_screen() {
    let mut fixture = three_query_fixture();
    act(&mut fixture, Action::OpenSettings);

    toggle(&mut fixture, &quiet());
    assert!(sidebar(&fixture).settings_selected);

    act(
        &mut fixture,
        Action::SelectChannel {
            channel_id: quiet().id,
        },
    );
    assert!(sidebar(&fixture).settings_selected);
}

#[test]
fn a_deleted_channel_is_no_longer_displayed() {
    let mut fixture = three_query_fixture();
    toggle(&mut fixture, &quiet());

    ChannelConfigStore::new(fixture.store.clone()).save(&[quiet()]);
    fixture.core.reload_channels();

    assert_eq!(sidebar(&fixture).displayed_channel_ids, [quiet().id]);
}

#[test]
fn jumping_to_a_query_of_a_displayed_channel_keeps_every_displayed_channel() {
    let mut fixture = three_query_fixture();
    toggle(&mut fixture, &quiet());

    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: quiet_query().id,
        },
    );

    assert_eq!(
        sidebar(&fixture).displayed_channel_ids,
        [work().id, quiet().id]
    );
    assert_eq!(
        feed(&fixture).jump_target,
        Some(JumpTarget::Query {
            query_id: quiet_query().id
        })
    );
}

#[test]
fn toggling_a_sidebar_group_is_shown_and_persisted() {
    let mut fixture = three_query_fixture();
    let action = Action::ToggleSidebarGroup {
        group: group_of(&quiet()),
    };

    act(&mut fixture, action.clone());

    assert!(group(&fixture, 1).collapsed);
    assert!(!group(&fixture, 0).collapsed);
    assert!(new_core(&fixture.store).core.view().sidebar.groups[1].collapsed);
    act(&mut fixture, action);
    assert!(!group(&fixture, 1).collapsed);
}

#[test]
fn the_settings_row_is_selected_while_settings_are_open() {
    let mut fixture = three_query_fixture();

    act(&mut fixture, Action::OpenSettings);

    assert!(sidebar(&fixture).settings_selected);
}

// MARK: - Jump

#[test]
fn jumping_to_a_query_in_another_channel_selects_that_channel_and_expands_the_query() {
    let mut fixture = three_query_fixture();
    act(
        &mut fixture,
        Action::ToggleQueryCollapsed {
            query_id: quiet_query().id,
        },
    );
    assert!(feed_groups_collapsed_in_quiet(&mut fixture));

    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: quiet_query().id,
        },
    );

    assert_eq!(sidebar(&fixture).displayed_channel_ids, [quiet().id]);
    assert!(!fixture.core.state.is_query_collapsed(quiet_query().id));
    assert_eq!(
        feed(&fixture).jump_target,
        Some(JumpTarget::Query {
            query_id: quiet_query().id
        })
    );
}

/// Selects `静か`, verifies that the queries of that channel are folded, and restores the selection
fn feed_groups_collapsed_in_quiet(fixture: &mut Fixture) -> bool {
    act(
        fixture,
        Action::SelectChannel {
            channel_id: quiet().id,
        },
    );
    let collapsed = matches!(
        feed(fixture).body,
        FeedBody::Groups { ref groups } if groups[0].collapsed
    );
    act(
        fixture,
        Action::SelectChannel {
            channel_id: work().id,
        },
    );
    collapsed
}

#[test]
fn jumping_within_the_displayed_channel_keeps_the_selection() {
    let mut fixture = three_query_fixture();

    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: work_query().id,
        },
    );

    assert_eq!(sidebar(&fixture).displayed_channel_ids, [work().id]);
    assert!(fixture.store.get("selectedChannelID").is_none());
}

#[test]
fn jumping_leaves_the_settings_screen() {
    let mut fixture = three_query_fixture();
    act(&mut fixture, Action::OpenSettings);

    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: work_query().id,
        },
    );

    assert!(matches!(
        fixture.core.view().screen,
        ScreenView::Main { .. }
    ));
}

#[test]
fn jumping_to_a_query_of_a_deleted_channel_keeps_the_selection() {
    let store = Arc::new(MemoryStore::new());
    let orphan = td::query_with(0x14, "孤児", ChannelId::from_u128(0xDEAD));
    seed(
        &store,
        &[work(), quiet()],
        &[work_query(), orphan.clone()],
        &[GitHubHost::dot_com()],
    );
    let mut fixture = new_core(&store);

    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: orphan.id,
        },
    );

    assert_eq!(sidebar(&fixture).displayed_channel_ids, [work().id]);
    assert!(
        fixture.store.get("selectedChannelID").is_none(),
        "選択を書き換えない"
    );
    assert_eq!(
        feed(&fixture).jump_target,
        Some(JumpTarget::Query {
            query_id: orphan.id
        })
    );
}

#[test]
fn jumping_to_an_unknown_query_does_nothing() {
    let mut fixture = three_query_fixture();
    act(&mut fixture, Action::OpenSettings);

    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: QueryId::from_u128(0xBAD),
        },
    );

    assert!(matches!(
        fixture.core.view().screen,
        ScreenView::Settings { .. }
    ));
    assert_eq!(fixture.core.panel.jump_target, None);
}

#[test]
fn clearing_the_jump_target() {
    let mut fixture = three_query_fixture();
    act(
        &mut fixture,
        Action::JumpToQuery {
            query_id: work_query().id,
        },
    );

    act(&mut fixture, Action::ClearJumpTarget);

    assert_eq!(feed(&fixture).jump_target, None);
}

// MARK: - Reorder

#[test]
fn moving_a_query_onto_a_row_of_another_channel_reassigns_and_saves_in_display_order() {
    let mut fixture = three_query_fixture();

    act(
        &mut fixture,
        Action::MoveQuery {
            query_id: work_query().id,
            target: QueryDropTarget::Query {
                query_id: quiet_query().id,
                after: true,
            },
        },
    );

    assert_eq!(query_ids(&fixture, 0), [0x13]);
    assert_eq!(query_ids(&fixture, 1), [0x12, 0x11]);
    let stored =
        QueryConfigStore::new(fixture.store.clone()).load(&crate::test_support::ja_names());
    assert_eq!(
        stored.iter().map(|q| q.channel_id).collect::<Vec<_>>(),
        [work().id, quiet().id, quiet().id]
    );
    assert_eq!(
        fixture.core.state.configs, stored,
        "次のtickを待たず画面に反映する"
    );
}

#[test]
fn moving_a_query_onto_a_group_header_puts_it_first_in_that_group() {
    let mut fixture = three_query_fixture();

    act(
        &mut fixture,
        Action::MoveQuery {
            query_id: quiet_query().id,
            target: QueryDropTarget::GroupHeader {
                group: group_of(&work()),
            },
        },
    );

    assert_eq!(query_ids(&fixture, 0), [0x12, 0x11, 0x13]);
    assert_eq!(query_ids(&fixture, 1), Vec::<u128>::new());
}

#[test]
fn a_move_that_changes_nothing_writes_nothing() {
    let mut fixture = three_query_fixture();
    let before = fixture.store.get("sections.v1");

    act(
        &mut fixture,
        Action::MoveQuery {
            query_id: work_query().id,
            target: QueryDropTarget::Query {
                query_id: work_query().id,
                after: true,
            },
        },
    );

    assert_eq!(fixture.store.get("sections.v1"), before);
}

#[test]
fn moving_a_channel_reorders_the_sidebar_and_the_menu_bar_segments() {
    let mut fixture = three_query_fixture();
    // Also shows `静か` in the menu bar
    let store = fixture.store.clone();
    ChannelConfigStore::new(store).save(&[
        work(),
        ChannelConfig {
            shows_in_menu_bar: true,
            ..quiet()
        },
    ]);
    fixture.core.reload_channels();
    fixture
        .core
        .finish_tick(TickOutcome::Updated(snapshot_of(&[]), Vec::new()));

    act(
        &mut fixture,
        Action::MoveChannel {
            channel_id: quiet().id,
            target: group_of(&work()),
            after: false,
        },
    );

    let names: Vec<_> = sidebar(&fixture)
        .groups
        .iter()
        .map(|g| g.channel.as_ref().unwrap().name.clone())
        .collect();
    assert_eq!(names, ["静か", "仕事"]);
    let segments: Vec<_> = fixture
        .core
        .menu_bar()
        .segments
        .iter()
        .map(|s| s.channel_id)
        .collect();
    assert_eq!(segments, [quiet().id, work().id]);
    let stored: Vec<_> = ChannelConfigStore::new(fixture.store.clone())
        .load(&crate::test_support::ja_names())
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(stored, [quiet().id, work().id]);
}

#[test]
fn moving_a_channel_onto_itself_does_nothing() {
    let mut fixture = three_query_fixture();
    let before = fixture.store.get("channels.v1");

    act(
        &mut fixture,
        Action::MoveChannel {
            channel_id: work().id,
            target: group_of(&work()),
            after: true,
        },
    );

    assert_eq!(fixture.store.get("channels.v1"), before);
}

// MARK: - Add

#[test]
fn adding_a_channel_creates_it_with_a_generated_id_and_opens_its_editor() {
    let mut fixture = three_query_fixture();

    act(
        &mut fixture,
        Action::AddChannel {
            name: "新しいチャンネル".to_owned(),
        },
    );

    let sidebar = sidebar(&fixture);
    assert_eq!(sidebar.groups.len(), 3);
    let new = sidebar.groups[2].channel.as_ref().unwrap();
    assert_eq!(new.name, "新しいチャンネル");
    assert_eq!(new.symbol, "tray.full");
    assert_eq!(
        ChannelConfigStore::new(fixture.store.clone())
            .load(&crate::test_support::ja_names())
            .len(),
        3,
        "保存される"
    );
    assert!(matches!(
        fixture.core.view().dialog,
        Some(DialogView::ChannelEditor(ref editor)) if editor.channel_id == new.id
    ));
}

#[test]
fn adding_a_query_creates_it_in_the_channel_and_opens_its_editor() {
    let mut fixture = three_query_fixture();

    act(
        &mut fixture,
        Action::AddQuery {
            channel_id: quiet().id,
            name: "新しいクエリ".to_owned(),
        },
    );

    let rows = group(&fixture, 1).queries;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].name, "新しいクエリ");
    let stored =
        QueryConfigStore::new(fixture.store.clone()).load(&crate::test_support::ja_names());
    assert_eq!(stored[3].search_query, "is:open is:pr review-requested:@me");
    assert_eq!(stored[3].channel_id, quiet().id);
    assert!(matches!(
        fixture.core.view().dialog,
        Some(DialogView::QueryEditor(ref editor)) if editor.query_id == rows[1].id
    ));
}

fn finish_with(fixture: &mut Fixture, queries: Vec<crate::models::QuerySnapshot>) {
    fixture
        .core
        .finish_tick(TickOutcome::Updated(td::snapshot(queries), Vec::new()));
}

fn pr_items(ids: &[&str]) -> Vec<WorkItem> {
    ids.iter().map(|id| td::pr_item(id)).collect()
}

#[test]
fn a_channel_group_counts_an_item_matched_by_two_of_its_queries_once() {
    let mut fixture = three_query_fixture();
    finish_with(
        &mut fixture,
        vec![
            td::query_snapshot(work_query().id, pr_items(&["PR_1", "PR_2"])),
            td::query_snapshot(QueryId::from_u128(0x13), pr_items(&["PR_2", "PR_3"])),
            td::query_snapshot(quiet_query().id, pr_items(&["PR_2"])),
        ],
    );

    let sidebar = sidebar(&fixture);

    // The two queries of `仕事` return 2+2=4 items, but PR_2 is in both, so the row counts 3. PR_2 in another channel does not count
    assert_eq!(sidebar.groups[0].item_count, 3);
    assert_eq!(sidebar.groups[1].item_count, 1);
}

fn orphan_fixture() -> Fixture {
    let store = Arc::new(MemoryStore::new());
    let gone = ChannelId::from_u128(0xDEAD);
    seed(
        &store,
        &[work()],
        &[
            work_query(),
            td::query_with(0x14, "孤児1", gone),
            td::query_with(0x15, "孤児2", gone),
        ],
        &[GitHubHost::dot_com()],
    );
    new_core(&store)
}

#[test]
fn the_unaffiliated_group_counts_an_item_matched_by_two_queries_once() {
    let mut fixture = orphan_fixture();
    finish_with(
        &mut fixture,
        vec![
            td::query_snapshot(work_query().id, pr_items(&["PR_1"])),
            td::query_snapshot(QueryId::from_u128(0x14), pr_items(&["PR_5", "PR_6"])),
            td::query_snapshot(QueryId::from_u128(0x15), pr_items(&["PR_5"])),
        ],
    );

    let last = group(&fixture, 1);

    assert_eq!(last.group, SidebarGroup::Unaffiliated);
    assert_eq!(last.item_count, 2);
    assert_eq!(
        last.queries
            .iter()
            .map(|query| query.count)
            .collect::<Vec<_>>(),
        [2, 1],
        "クエリ行は、それぞれの取得件数のまま"
    );
}

#[test]
fn a_group_without_a_snapshot_counts_zero() {
    let fixture = orphan_fixture();

    assert_eq!(group(&fixture, 0).item_count, 0);
    assert_eq!(group(&fixture, 1).item_count, 0);
}

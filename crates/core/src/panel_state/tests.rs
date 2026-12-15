use super::*;
use crate::ids::ChannelId;
use crate::kv_store::MemoryStore;

fn store() -> Arc<MemoryStore> {
    Arc::new(MemoryStore::new())
}

fn panel(store: &Arc<MemoryStore>) -> PanelState {
    PanelState::new(store.clone())
}

fn group(n: u128) -> SidebarGroup {
    SidebarGroup::Channel {
        channel_id: ChannelId::from_u128(n),
    }
}

#[test]
fn starts_on_the_main_screen_with_the_default_layout() {
    let panel = panel(&store());

    assert_eq!(panel.screen, Screen::Main);
    assert_eq!(panel.dialog, None);
    assert_eq!(
        panel.widths,
        PaneWidths {
            sidebar: 240.0,
            feed: 390.0,
            activity: 390.0
        }
    );
    assert!(panel.activity_visible);
    assert_eq!(panel.activity_tab, ActivityTab::Unread);
    assert_eq!(panel.panel_width(), 240.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0);
}

#[test]
fn stored_widths_are_rounded_on_load() {
    let store = store();
    store.set("sidebarWidth", "210.4");
    store.set("workColumnWidth", "401.5");
    store.set("rightPaneWidth", "333");

    let panel = panel(&store);

    assert_eq!(panel.widths.sidebar, 210.0);
    assert_eq!(panel.widths.feed, 402.0);
    assert_eq!(panel.widths.activity, 333.0);
}

#[test]
fn non_positive_or_non_numeric_widths_fall_back_to_the_defaults() {
    let store = store();
    store.set("sidebarWidth", "0");
    store.set("workColumnWidth", "-5");
    store.set("rightPaneWidth", "\"wide\"");

    assert_eq!(panel(&store).widths, PaneWidths::default());
}

#[test]
fn the_stored_width_is_not_clamped_on_load() {
    let store = store();
    store.set("sidebarWidth", "1000");

    assert_eq!(panel(&store).widths.sidebar, 1000.0);
}

#[test]
fn activity_width_falls_back_to_the_legacy_notification_column() {
    let store = store();
    store.set("notificationColumnWidth", "321.2");

    assert_eq!(panel(&store).widths.activity, 321.0);
    store.set("rightPaneWidth", "280");
    assert_eq!(panel(&store).widths.activity, 280.0);
}

#[test]
fn feed_width_is_derived_from_the_legacy_popover_width() {
    let store = store();
    store.set("popoverWidth", "900");
    store.set("sidebarWidth", "200");
    store.set("notificationColumnWidth", "300");

    // 900 - 200 - 1 - (300 + 1) - 1 - 40 = 357
    assert_eq!(panel(&store).widths.feed, 357.0);
}

#[test]
fn the_legacy_derivation_leaves_out_a_hidden_notification_column_and_has_a_minimum() {
    let store = store();
    store.set("popoverWidth", "900");
    store.set("notificationsPaneVisible", "false");
    // 900 - 240 - 1 - 0 - 1 - 40 = 618
    assert_eq!(panel(&store).widths.feed, 618.0);

    store.set("popoverWidth", "400");
    assert_eq!(panel(&store).widths.feed, 300.0);
}

#[test]
fn a_stored_feed_width_wins_over_the_legacy_popover_width() {
    let store = store();
    store.set("popoverWidth", "900");
    store.set("workColumnWidth", "350");

    assert_eq!(panel(&store).widths.feed, 350.0);
}

#[test]
fn activity_visibility_uses_the_stored_value_first() {
    let store = store();
    store.set("notificationsPaneVisible", "true");
    store.set("rightPaneVisible", "false");

    assert!(!panel(&store).activity_visible);
}

#[test]
fn activity_visibility_migrates_from_the_legacy_panes() {
    let store = store();
    // The notification pane defaults to true
    assert!(panel(&store).activity_visible);

    store.set("notificationsPaneVisible", "false");
    assert!(!panel(&store).activity_visible);

    store.set("timelinePaneVisible", "true");
    assert!(panel(&store).activity_visible);
}

#[test]
fn toggling_the_activity_persists_and_resets_the_tab() {
    let store = store();
    let mut panel = panel(&store);
    panel.activity_tab = ActivityTab::Archived;

    panel.toggle_activity();

    assert!(!panel.activity_visible);
    assert_eq!(panel.activity_tab, ActivityTab::Unread);
    assert_eq!(store.get("rightPaneVisible").as_deref(), Some("false"));
    assert!(!PanelState::new(store.clone()).activity_visible);
    panel.toggle_activity();
    assert_eq!(store.get("rightPaneVisible").as_deref(), Some("true"));
}

#[test]
fn collapsed_groups_toggle_and_persist_by_key() {
    let store = store();
    let mut panel = panel(&store);

    panel.toggle_group_collapsed(group(2));
    panel.toggle_group_collapsed(SidebarGroup::Unaffiliated);

    assert!(panel.is_group_collapsed(group(2)));
    assert!(!panel.is_group_collapsed(group(3)));
    let saved: Vec<String> =
        serde_json::from_str(&store.get("collapsedSidebarChannels").unwrap()).unwrap();
    assert_eq!(saved, [group(2).key(), "unaffiliated".to_owned()]);
    assert!(PanelState::new(store.clone()).is_group_collapsed(SidebarGroup::Unaffiliated));

    panel.toggle_group_collapsed(group(2));
    assert!(!panel.is_group_collapsed(group(2)));
    assert_eq!(
        store.get("collapsedSidebarChannels").as_deref(),
        Some(r#"["unaffiliated"]"#)
    );
}

#[test]
fn unknown_collapsed_keys_survive_a_round_trip() {
    let store = store();
    store.set("collapsedSidebarChannels", r#"["gone-channel"]"#);
    let mut panel = panel(&store);

    panel.toggle_group_collapsed(SidebarGroup::Unaffiliated);

    assert_eq!(
        store.get("collapsedSidebarChannels").as_deref(),
        Some(r#"["gone-channel","unaffiliated"]"#)
    );
}

#[test]
fn checks_toggle_per_pull_request() {
    let mut panel = panel(&store());

    panel.toggle_checks("PR_1");
    assert!(panel.is_checks_expanded("PR_1"));
    assert!(!panel.is_checks_expanded("PR_2"));
    panel.toggle_checks("PR_1");
    assert!(!panel.is_checks_expanded("PR_1"));
}

#[test]
fn opening_the_settings_screen_resets_the_session_state_of_the_main_screen() {
    let mut panel = panel(&store());
    panel.toggle_checks("PR_1");
    panel.activity_tab = ActivityTab::Archived;

    panel.open_settings();

    assert_eq!(
        panel.screen,
        Screen::Settings {
            add_host: None,
            recording_shortcut: false,
            yaml_draft: None
        }
    );
    assert!(!panel.is_checks_expanded("PR_1"));
    assert_eq!(panel.activity_tab, ActivityTab::Unread);
}

#[test]
fn opening_the_settings_screen_twice_keeps_what_is_being_typed() {
    let mut panel = panel(&store());
    panel.open_settings();
    panel.screen = Screen::Settings {
        add_host: Some("ghes".to_owned()),
        recording_shortcut: false,
        yaml_draft: None,
    };

    panel.open_settings();

    assert_eq!(
        panel.screen,
        Screen::Settings {
            add_host: Some("ghes".to_owned()),
            recording_shortcut: false,
            yaml_draft: None
        }
    );
    panel.close_settings();
    assert_eq!(panel.screen, Screen::Main);
}

#[test]
fn a_drag_keeps_its_base_until_it_ends_and_then_saves_all_three_widths() {
    let store = store();
    let mut panel = panel(&store);

    panel.drag_pane(PaneHandle::SidebarFeed, 10.0, WindowStyle::Floating);
    panel.drag_pane(PaneHandle::SidebarFeed, 30.0, WindowStyle::Floating);

    // The cumulative movement is measured from the base values (240, 390)
    assert_eq!((panel.widths.sidebar, panel.widths.feed), (270.0, 360.0));
    assert_eq!(store.get("sidebarWidth"), None);

    panel.end_drag();

    assert_eq!(store.get("sidebarWidth").as_deref(), Some("270"));
    assert_eq!(store.get("workColumnWidth").as_deref(), Some("360"));
    assert_eq!(store.get("rightPaneWidth").as_deref(), Some("390"));
    // After the drag ends, the next drag starts from new base values
    panel.drag_pane(PaneHandle::SidebarFeed, 10.0, WindowStyle::Floating);
    assert_eq!(panel.widths.sidebar, 280.0);
}

#[test]
fn a_drag_on_another_handle_takes_a_new_base() {
    let mut panel = panel(&store());
    panel.drag_pane(PaneHandle::SidebarFeed, 30.0, WindowStyle::Floating);

    panel.drag_pane(PaneHandle::FeedActivity, -20.0, WindowStyle::Floating);

    // Moved -20 from the feed (360) and the activity (390)
    assert_eq!((panel.widths.feed, panel.widths.activity), (340.0, 410.0));
}

#[test]
fn a_non_finite_drag_is_ignored() {
    let mut panel = panel(&store());

    panel.drag_pane(PaneHandle::SidebarFeed, f64::NAN, WindowStyle::Floating);
    panel.drag_pane(
        PaneHandle::SidebarFeed,
        f64::INFINITY,
        WindowStyle::Floating,
    );

    assert_eq!(panel.widths, PaneWidths::default());
}

#[test]
fn saved_widths_are_read_back() {
    let store = store();
    let mut panel = panel(&store);
    panel.drag_pane(PaneHandle::RightEdge, 41.0, WindowStyle::Floating);
    panel.end_drag();

    assert_eq!(PanelState::new(store).widths, panel.widths);
}

#[test]
fn widths_are_written_as_integer_json() {
    let store = store();
    let mut panel = panel(&store);
    panel.drag_pane(PaneHandle::SidebarFeed, 12.0, WindowStyle::Floating);
    panel.end_drag();

    assert_eq!(store.get("sidebarWidth").as_deref(), Some("252"));
}

#[test]
fn a_standard_drag_leaves_the_stored_feed_width_alone() {
    let store = store();
    let mut panel = panel(&store);

    panel.drag_pane(PaneHandle::SidebarFeed, 30.0, WindowStyle::Standard);
    panel.drag_pane(PaneHandle::FeedActivity, -20.0, WindowStyle::Standard);
    panel.end_drag();

    assert_eq!(
        panel.widths,
        PaneWidths {
            sidebar: 270.0,
            feed: 390.0,
            activity: 410.0
        }
    );
    assert_eq!(store.get("workColumnWidth").as_deref(), Some("390"));
    assert_eq!(PanelState::new(store).widths, panel.widths);
}

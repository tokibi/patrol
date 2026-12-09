use super::*;
use crate::layout::PaneHandle;

fn layout(fixture: &Fixture) -> crate::view_state::LayoutView {
    fixture.core.view().layout
}

#[test]
fn the_default_layout_has_the_default_widths_and_a_derived_panel_width() {
    let fixture = two_channel_fixture();

    let layout = layout(&fixture);

    assert_eq!(
        (
            layout.sidebar_width,
            layout.feed_width,
            layout.activity_width
        ),
        (200.0, 390.0, 390.0)
    );
    assert!(layout.activity_visible);
    assert_eq!(layout.panel_width, 200.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0);
}

#[test]
fn a_boundary_drag_moves_width_between_two_panes_without_changing_the_panel_width() {
    let mut fixture = two_channel_fixture();
    let before = layout(&fixture).panel_width;

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: 12.4,
        },
    );
    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: 40.0,
        },
    );

    let after = layout(&fixture);
    assert_eq!((after.sidebar_width, after.feed_width), (240.0, 350.0));
    assert_eq!(after.panel_width, before);
}

#[test]
fn the_edge_handles_resize_the_feed_and_the_panel() {
    let mut fixture = two_channel_fixture();

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::RightEdge,
            dx: 30.0,
        },
    );
    act(&mut fixture, Action::EndPaneDrag);
    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::LeftEdge,
            dx: -20.0,
        },
    );

    let layout = layout(&fixture);
    assert_eq!(layout.feed_width, 440.0);
    assert_eq!(layout.panel_width, 200.0 + 8.0 + 440.0 + 1.0 + 390.0 + 8.0);
}

#[test]
fn widths_are_saved_only_when_the_drag_ends_under_the_swift_keys() {
    let mut fixture = two_channel_fixture();

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::FeedActivity,
            dx: -50.0,
        },
    );
    assert_eq!(fixture.store.get("rightPaneWidth"), None);

    act(&mut fixture, Action::EndPaneDrag);

    assert_eq!(fixture.store.get("sidebarWidth").as_deref(), Some("200"));
    assert_eq!(fixture.store.get("workColumnWidth").as_deref(), Some("340"));
    assert_eq!(fixture.store.get("rightPaneWidth").as_deref(), Some("440"));
    let restarted = new_core(&fixture.store);
    assert_eq!(restarted.core.view().layout.feed_width, 340.0);
}

#[test]
fn the_dragged_widths_stay_inside_their_ranges() {
    let mut fixture = two_channel_fixture();

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: -9999.0,
        },
    );
    assert_eq!(layout(&fixture).sidebar_width, 160.0);
    act(&mut fixture, Action::EndPaneDrag);
    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::FeedActivity,
            dx: 9999.0,
        },
    );
    assert_eq!(layout(&fixture).activity_width, 260.0);
}

#[test]
fn a_boundary_that_is_not_shown_cannot_be_dragged() {
    let mut fixture = two_channel_fixture();
    act(&mut fixture, Action::ToggleActivity);

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::FeedActivity,
            dx: 50.0,
        },
    );

    assert_eq!(layout(&fixture).feed_width, 390.0);
}

#[test]
fn toggling_the_activity_changes_only_the_panel_width_and_is_saved() {
    let mut fixture = two_channel_fixture();

    act(&mut fixture, Action::ToggleActivity);

    let hidden = layout(&fixture);
    assert!(!hidden.activity_visible);
    assert_eq!(hidden.activity_width, 390.0);
    assert_eq!(hidden.panel_width, 200.0 + 8.0 + 390.0 + 8.0);
    assert_eq!(
        fixture.store.get("rightPaneVisible").as_deref(),
        Some("false")
    );
    assert!(!new_core(&fixture.store).core.view().layout.activity_visible);

    act(&mut fixture, Action::ToggleActivity);
    assert_eq!(
        layout(&fixture).panel_width,
        200.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0
    );
}

#[test]
fn saved_pane_widths_and_visibility_are_restored_from_the_swift_keys() {
    let store = Arc::new(MemoryStore::new());
    store.set("sidebarWidth", "250");
    store.set("workColumnWidth", "420");
    store.set("rightPaneWidth", "300");
    store.set("rightPaneVisible", "false");
    seed(&store, &[work()], &[], &[GitHubHost::dot_com()]);

    let fixture = new_core(&store);

    let layout = layout(&fixture);
    assert_eq!(
        (
            layout.sidebar_width,
            layout.feed_width,
            layout.activity_width,
            layout.activity_visible
        ),
        (250.0, 420.0, 300.0, false)
    );
}

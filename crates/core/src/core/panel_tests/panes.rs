use super::*;
use crate::layout::PaneHandle;
use crate::shell_settings::WindowStyle;
use crate::view_state::FrameView;

fn layout(fixture: &Fixture) -> crate::view_state::LayoutView {
    fixture.core.view().layout
}

fn floating_frame(layout: &crate::view_state::LayoutView) -> (f64, f64) {
    match layout.frame {
        FrameView::Floating {
            feed_width,
            panel_width,
        } => (feed_width, panel_width),
        FrameView::Standard { .. } => panic!("not the floating frame"),
    }
}

#[test]
fn the_default_layout_has_the_default_widths_and_a_derived_panel_width() {
    let fixture = two_channel_fixture();

    let layout = layout(&fixture);

    assert_eq!(
        (layout.sidebar_width, layout.activity_width),
        (240.0, 390.0)
    );
    assert!(layout.activity_visible);
    assert_eq!(
        layout.frame,
        FrameView::Floating {
            feed_width: 390.0,
            panel_width: 240.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0
        }
    );
}

#[test]
fn a_boundary_drag_moves_width_between_two_panes_without_changing_the_panel_width() {
    let mut fixture = two_channel_fixture();
    let before = floating_frame(&layout(&fixture)).1;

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
    assert_eq!(after.sidebar_width, 280.0);
    assert_eq!(floating_frame(&after), (350.0, before));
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
    assert_eq!(
        floating_frame(&layout),
        (440.0, 240.0 + 8.0 + 440.0 + 1.0 + 390.0 + 8.0)
    );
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

    assert_eq!(fixture.store.get("sidebarWidth").as_deref(), Some("240"));
    assert_eq!(fixture.store.get("workColumnWidth").as_deref(), Some("340"));
    assert_eq!(fixture.store.get("rightPaneWidth").as_deref(), Some("440"));
    let restarted = new_core(&fixture.store);
    assert_eq!(floating_frame(&restarted.core.view().layout).0, 340.0);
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

    assert_eq!(floating_frame(&layout(&fixture)).0, 390.0);
}

#[test]
fn toggling_the_activity_changes_only_the_panel_width_and_is_saved() {
    let mut fixture = two_channel_fixture();

    act(&mut fixture, Action::ToggleActivity);

    let hidden = layout(&fixture);
    assert!(!hidden.activity_visible);
    assert_eq!(hidden.activity_width, 390.0);
    assert_eq!(floating_frame(&hidden).1, 240.0 + 8.0 + 390.0 + 8.0);
    assert_eq!(
        fixture.store.get("rightPaneVisible").as_deref(),
        Some("false")
    );
    assert!(!new_core(&fixture.store).core.view().layout.activity_visible);

    act(&mut fixture, Action::ToggleActivity);
    assert_eq!(
        floating_frame(&layout(&fixture)).1,
        240.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0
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
            floating_frame(&layout).0,
            layout.activity_width,
            layout.activity_visible
        ),
        (250.0, 420.0, 300.0, false)
    );
}

fn standard_fixture() -> Fixture {
    let mut fixture = two_channel_fixture();
    act(
        &mut fixture,
        Action::SetWindowStyle {
            style: WindowStyle::Standard,
        },
    );
    fixture
}

#[test]
fn the_standard_frame_publishes_the_minimum_width_with_the_feed_at_its_minimum() {
    let mut fixture = standard_fixture();

    assert_eq!(
        layout(&fixture).frame,
        FrameView::Standard {
            min_width: 240.0 + 8.0 + 300.0 + 1.0 + 390.0 + 8.0
        }
    );
    act(&mut fixture, Action::ToggleActivity);
    assert_eq!(
        layout(&fixture).frame,
        FrameView::Standard {
            min_width: 240.0 + 8.0 + 300.0 + 8.0
        }
    );
}

#[test]
fn in_the_standard_style_a_sidebar_drag_changes_only_the_sidebar() {
    let mut fixture = standard_fixture();

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: 40.0,
        },
    );
    act(&mut fixture, Action::EndPaneDrag);

    assert_eq!(layout(&fixture).sidebar_width, 280.0);
    assert_eq!(fixture.store.get("sidebarWidth").as_deref(), Some("280"));
    assert_eq!(fixture.store.get("workColumnWidth").as_deref(), Some("390"));
    assert_eq!(
        layout(&fixture).frame,
        FrameView::Standard {
            min_width: 280.0 + 8.0 + 300.0 + 1.0 + 390.0 + 8.0
        }
    );
}

#[test]
fn in_the_standard_style_an_activity_drag_changes_only_the_activity() {
    let mut fixture = standard_fixture();

    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::FeedActivity,
            dx: -50.0,
        },
    );
    act(&mut fixture, Action::EndPaneDrag);

    assert_eq!(layout(&fixture).activity_width, 440.0);
    assert_eq!(fixture.store.get("workColumnWidth").as_deref(), Some("390"));
    assert_eq!(
        new_core(&fixture.store).core.view().layout.activity_width,
        440.0
    );
}

#[test]
fn in_the_standard_style_the_edge_handles_do_nothing() {
    let mut fixture = standard_fixture();
    let before = layout(&fixture);

    for handle in [PaneHandle::LeftEdge, PaneHandle::RightEdge] {
        act(&mut fixture, Action::DragPane { handle, dx: 60.0 });
    }
    act(&mut fixture, Action::EndPaneDrag);

    assert_eq!(layout(&fixture), before);
}

#[test]
fn switching_back_to_floating_restores_the_floating_frame_from_the_kept_widths() {
    let mut fixture = standard_fixture();
    act(
        &mut fixture,
        Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: 40.0,
        },
    );
    act(&mut fixture, Action::EndPaneDrag);

    act(
        &mut fixture,
        Action::SetWindowStyle {
            style: WindowStyle::Floating,
        },
    );

    assert_eq!(
        floating_frame(&layout(&fixture)),
        (390.0, 280.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0)
    );
}

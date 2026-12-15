//! Pane width decisions (Pane resizing in the Swift app's `PanelView`).
//!
//! Each pane owns its width, and the width of the whole panel is derived from their sum. A width is an integer number of points held in an `f64`
//! (stored as the same type as UserDefaults' `Double`). A drag amount is rounded before it is applied, so an integer base value gives an integer result
//! (a pane boundary at a fractional pixel makes the layout recompute again and again).

use serde::Deserialize;
use ts_rs::TS;

/// The width of the chrome-colored band around the card (right of the sidebar, right of the card)
pub const CARD_INSET: f64 = 8.0;
/// The upper limit of the derived total width
pub const MAX_PANEL_WIDTH: f64 = 1680.0;

/// Wide enough for the sidebar's bottom bar to show the add-channel button with its label, in Japanese too
pub const SIDEBAR_DEFAULT_WIDTH: f64 = 240.0;
pub const SIDEBAR_WIDTH_RANGE: (f64, f64) = (160.0, 400.0);
pub const FEED_DEFAULT_WIDTH: f64 = 390.0;
pub const FEED_MIN_WIDTH: f64 = 300.0;
pub const ACTIVITY_DEFAULT_WIDTH: f64 = 390.0;
pub const ACTIVITY_WIDTH_RANGE: (f64, f64) = (260.0, 700.0);

/// The width of the Divider between the feed and the activity
const DIVIDER_WIDTH: f64 = 1.0;

/// A resize handle. The drag amount is the cumulative movement since the drag started (positive to the right)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum PaneHandle {
    /// The border between the sidebar and the feed. Moves width between the two adjacent panes (the total width does not change)
    SidebarFeed,
    /// The border between the feed and the activity. Same as above
    FeedActivity,
    /// The left edge of the window. Changes only the feed width (dragging left increases it)
    LeftEdge,
    /// The right edge of the window. Changes only the feed width (dragging right increases it)
    RightEdge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneWidths {
    pub sidebar: f64,
    pub feed: f64,
    pub activity: f64,
}

impl Default for PaneWidths {
    fn default() -> Self {
        Self {
            sidebar: SIDEBAR_DEFAULT_WIDTH,
            feed: FEED_DEFAULT_WIDTH,
            activity: ACTIVITY_DEFAULT_WIDTH,
        }
    }
}

/// The base value of the pane width being moved, at the start of the drag. Kept until the drag is committed
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragBase {
    pub handle: PaneHandle,
    pub first: f64,
    pub second: f64,
}

impl PaneWidths {
    /// Total width = each pane width + the chrome band between the sidebar and the card + the chrome margin right of the card
    ///   + (while the activity is shown, a 1px Divider + the activity width).
    ///
    /// Toggling the activity shows up as a change in the total width, and does not affect the widths of other panes
    pub fn panel_width(&self, activity_visible: bool) -> f64 {
        self.sidebar
            + CARD_INSET
            + self.feed
            + if activity_visible {
                DIVIDER_WIDTH + self.activity
            } else {
                0.0
            }
            + CARD_INSET
    }

    pub fn min_width(&self, activity_visible: bool) -> f64 {
        Self {
            feed: FEED_MIN_WIDTH,
            ..*self
        }
        .panel_width(activity_visible)
    }

    /// The base value of the drag of that handle
    pub fn base_for(&self, handle: PaneHandle) -> DragBase {
        let (first, second) = match handle {
            PaneHandle::SidebarFeed => (self.sidebar, self.feed),
            PaneHandle::FeedActivity => (self.feed, self.activity),
            PaneHandle::LeftEdge | PaneHandle::RightEdge => (self.feed, 0.0),
        };
        DragBase {
            handle,
            first,
            second,
        }
    }

    /// Decides the width from the base value and the cumulative movement. The movement is rounded to whole points and kept within the allowed range.
    /// When `activity_visible` is false, the border between the feed and the activity does not move (it does not exist)
    pub fn resized(&self, base: DragBase, dx: f64, activity_visible: bool) -> Self {
        let dx = dx.round();
        match base.handle {
            PaneHandle::SidebarFeed => {
                let delta = clamp(
                    dx,
                    SIDEBAR_WIDTH_RANGE.0 - base.first,
                    (SIDEBAR_WIDTH_RANGE.1 - base.first).min(base.second - FEED_MIN_WIDTH),
                );
                Self {
                    sidebar: base.first + delta,
                    feed: base.second - delta,
                    ..*self
                }
            }
            PaneHandle::FeedActivity => {
                if !activity_visible {
                    return *self;
                }
                let delta = clamp(
                    dx,
                    (FEED_MIN_WIDTH - base.first).max(base.second - ACTIVITY_WIDTH_RANGE.1),
                    base.second - ACTIVITY_WIDTH_RANGE.0,
                );
                Self {
                    feed: base.first + delta,
                    activity: base.second - delta,
                    ..*self
                }
            }
            PaneHandle::LeftEdge | PaneHandle::RightEdge => {
                let dx = if base.handle == PaneHandle::LeftEdge {
                    -dx
                } else {
                    dx
                };
                let other_panes = self.panel_width(activity_visible) - self.feed;
                Self {
                    feed: clamp(
                        base.first + dx,
                        FEED_MIN_WIDTH,
                        MAX_PANEL_WIDTH - other_panes,
                    ),
                    ..*self
                }
            }
        }
    }

    pub fn resized_in_standard(&self, base: DragBase, dx: f64, activity_visible: bool) -> Self {
        let dx = dx.round();
        match base.handle {
            PaneHandle::SidebarFeed => Self {
                sidebar: clamp(
                    base.first + dx,
                    SIDEBAR_WIDTH_RANGE.0,
                    SIDEBAR_WIDTH_RANGE.1,
                ),
                ..*self
            },
            PaneHandle::FeedActivity if activity_visible => Self {
                activity: clamp(
                    base.second - dx,
                    ACTIVITY_WIDTH_RANGE.0,
                    ACTIVITY_WIDTH_RANGE.1,
                ),
                ..*self
            },
            PaneHandle::FeedActivity | PaneHandle::LeftEdge | PaneHandle::RightEdge => *self,
        }
    }
}

/// The lower bound takes priority (if the upper bound is below the lower bound, it is clamped to the lower bound)
fn clamp(value: f64, lower: f64, upper: f64) -> f64 {
    value.max(lower).min(lower.max(upper))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn widths(sidebar: f64, feed: f64, activity: f64) -> PaneWidths {
        PaneWidths {
            sidebar,
            feed,
            activity,
        }
    }

    #[test]
    fn panel_width_adds_the_chrome_bands_and_the_divider() {
        let widths = widths(200.0, 390.0, 390.0);
        assert_eq!(widths.panel_width(false), 200.0 + 8.0 + 390.0 + 8.0);
        assert_eq!(
            widths.panel_width(true),
            200.0 + 8.0 + 390.0 + 1.0 + 390.0 + 8.0
        );
    }

    #[test]
    fn sidebar_boundary_moves_width_between_the_two_panes() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::SidebarFeed);

        let resized = current.resized(base, 30.0, true);

        assert_eq!(resized, widths(230.0, 360.0, 390.0));
    }

    #[test]
    fn sidebar_boundary_stops_at_the_sidebar_range() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::SidebarFeed);

        assert_eq!(current.resized(base, -500.0, true).sidebar, 160.0);
        // The upper bound is 400, but the feed's minimum width (300) takes effect first
        assert_eq!(
            current.resized(base, 500.0, true),
            widths(290.0, 300.0, 390.0)
        );
    }

    #[test]
    fn sidebar_boundary_stops_at_the_sidebar_maximum_when_the_feed_is_wide() {
        let current = widths(200.0, 900.0, 390.0);
        let base = current.base_for(PaneHandle::SidebarFeed);

        assert_eq!(
            current.resized(base, 500.0, true),
            widths(400.0, 700.0, 390.0)
        );
    }

    #[test]
    fn activity_boundary_moves_width_between_the_two_panes() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::FeedActivity);

        assert_eq!(
            current.resized(base, -40.0, true),
            widths(200.0, 350.0, 430.0)
        );
    }

    #[test]
    fn activity_boundary_stops_at_the_feed_minimum_and_the_activity_range() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::FeedActivity);

        // To the left: the feed goes down to 300 (the activity is 480)
        assert_eq!(
            current.resized(base, -999.0, true),
            widths(200.0, 300.0, 480.0)
        );
        // To the right: the activity goes down to 260 (the feed is 520)
        assert_eq!(
            current.resized(base, 999.0, true),
            widths(200.0, 520.0, 260.0)
        );
    }

    #[test]
    fn activity_boundary_stops_at_the_activity_maximum() {
        let current = widths(200.0, 600.0, 600.0);
        let base = current.base_for(PaneHandle::FeedActivity);

        assert_eq!(
            current.resized(base, -999.0, true),
            widths(200.0, 500.0, 700.0)
        );
    }

    #[test]
    fn activity_boundary_does_nothing_while_the_activity_is_hidden() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::FeedActivity);

        assert_eq!(current.resized(base, 50.0, false), current);
    }

    #[test]
    fn right_edge_grows_the_feed_and_left_edge_mirrors_it() {
        let current = widths(200.0, 390.0, 390.0);

        let right = current.resized(current.base_for(PaneHandle::RightEdge), 25.0, true);
        let left = current.resized(current.base_for(PaneHandle::LeftEdge), -25.0, true);

        assert_eq!(right.feed, 415.0);
        assert_eq!(left.feed, 415.0);
        assert_eq!((right.sidebar, right.activity), (200.0, 390.0));
    }

    #[test]
    fn edges_stop_at_the_feed_minimum_and_the_maximum_panel_width() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::RightEdge);

        assert_eq!(current.resized(base, -999.0, true).feed, 300.0);
        // Width of the other panes = 200 + 8 + 1 + 390 + 8 = 607. 1680 - 607 = 1073
        assert_eq!(current.resized(base, 9999.0, true).feed, 1073.0);
        // When the activity is hidden, the other panes are 216 less
        assert_eq!(current.resized(base, 9999.0, false).feed, 1680.0 - 216.0);
    }

    #[test]
    fn standard_sidebar_boundary_changes_only_the_sidebar() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::SidebarFeed);

        assert_eq!(
            current.resized_in_standard(base, 30.0, true),
            widths(230.0, 390.0, 390.0)
        );
        assert_eq!(
            current.resized_in_standard(base, -500.0, true).sidebar,
            160.0
        );
        assert_eq!(
            current.resized_in_standard(base, 500.0, true).sidebar,
            400.0
        );
    }

    #[test]
    fn standard_activity_boundary_changes_only_the_activity() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::FeedActivity);

        assert_eq!(
            current.resized_in_standard(base, -40.0, true),
            widths(200.0, 390.0, 430.0)
        );
        assert_eq!(
            current.resized_in_standard(base, -9999.0, true).activity,
            700.0
        );
        assert_eq!(
            current.resized_in_standard(base, 9999.0, true).activity,
            260.0
        );
        assert_eq!(current.resized_in_standard(base, 50.0, false), current);
    }

    #[test]
    fn standard_edges_do_not_resize_anything() {
        let current = widths(200.0, 390.0, 390.0);

        for handle in [PaneHandle::LeftEdge, PaneHandle::RightEdge] {
            let base = current.base_for(handle);
            assert_eq!(current.resized_in_standard(base, 80.0, true), current);
        }
    }

    #[test]
    fn min_width_is_the_panel_width_with_the_feed_at_its_minimum() {
        let current = widths(200.0, 700.0, 390.0);

        assert_eq!(
            current.min_width(true),
            200.0 + 8.0 + 300.0 + 1.0 + 390.0 + 8.0
        );
        assert_eq!(current.min_width(false), 200.0 + 8.0 + 300.0 + 8.0);
    }

    #[test]
    fn drag_amount_is_rounded_before_it_is_applied() {
        let current = widths(200.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::SidebarFeed);

        assert_eq!(current.resized(base, 10.4, true).sidebar, 210.0);
        assert_eq!(current.resized(base, 10.5, true).sidebar, 211.0);
        assert_eq!(current.resized(base, -10.5, true).sidebar, 189.0);
    }

    #[test]
    fn a_base_outside_the_range_snaps_to_the_nearest_allowed_value() {
        // Moving from a stored value out of range (reading does not clamp) lands at the edge of the allowed range
        let current = widths(1000.0, 390.0, 390.0);
        let base = current.base_for(PaneHandle::SidebarFeed);

        assert_eq!(current.resized(base, 0.0, true).sidebar, 400.0);
    }

    proptest! {
        #[test]
        fn boundary_drags_keep_the_pair_sum(
            sidebar in 160u32..=400, feed in 300u32..=900, activity in 260u32..=700,
            dx in -2000.0f64..2000.0,
        ) {
            let current = widths(f64::from(sidebar), f64::from(feed), f64::from(activity));
            let sidebar_base = current.base_for(PaneHandle::SidebarFeed);
            let resized = current.resized(sidebar_base, dx, true);
            prop_assert_eq!(resized.sidebar + resized.feed, current.sidebar + current.feed);
            prop_assert_eq!(resized.activity, current.activity);

            let activity_base = current.base_for(PaneHandle::FeedActivity);
            let resized = current.resized(activity_base, dx, true);
            prop_assert_eq!(resized.feed + resized.activity, current.feed + current.activity);
            prop_assert_eq!(resized.sidebar, current.sidebar);
        }

        #[test]
        fn resized_widths_stay_inside_their_ranges_and_integral(
            sidebar in 160u32..=400, feed in 300u32..=900, activity in 260u32..=700,
            dx in -2000.0f64..2000.0,
        ) {
            let current = widths(f64::from(sidebar), f64::from(feed), f64::from(activity));
            for handle in [PaneHandle::SidebarFeed, PaneHandle::FeedActivity,
                           PaneHandle::LeftEdge, PaneHandle::RightEdge] {
                let resized = current.resized(current.base_for(handle), dx, true);
                prop_assert!((SIDEBAR_WIDTH_RANGE.0..=SIDEBAR_WIDTH_RANGE.1).contains(&resized.sidebar));
                prop_assert!(resized.feed >= FEED_MIN_WIDTH);
                prop_assert!((ACTIVITY_WIDTH_RANGE.0..=ACTIVITY_WIDTH_RANGE.1).contains(&resized.activity));
                prop_assert_eq!(resized.feed.fract(), 0.0);
                prop_assert_eq!(resized.sidebar.fract(), 0.0);
                prop_assert_eq!(resized.activity.fract(), 0.0);
            }
        }

        #[test]
        fn edge_drags_never_exceed_the_maximum_panel_width(
            sidebar in 160u32..=400, feed in 300u32..=900, activity in 260u32..=700,
            dx in -3000.0f64..3000.0, visible in any::<bool>(),
        ) {
            let current = widths(f64::from(sidebar), f64::from(feed), f64::from(activity));
            prop_assume!(current.panel_width(visible) <= MAX_PANEL_WIDTH);
            for handle in [PaneHandle::LeftEdge, PaneHandle::RightEdge] {
                let resized = current.resized(current.base_for(handle), dx, visible);
                prop_assert!(resized.panel_width(visible) <= MAX_PANEL_WIDTH);
            }
        }

        #[test]
        fn dragging_back_to_zero_restores_the_base(
            sidebar in 160u32..=400, feed in 300u32..=900, activity in 260u32..=700,
            dx in -2000.0f64..2000.0,
        ) {
            let current = widths(f64::from(sidebar), f64::from(feed), f64::from(activity));
            let base = current.base_for(PaneHandle::SidebarFeed);
            let moved = current.resized(base, dx, true);
            // The base value is fixed, so when the cumulative movement returns to 0 the width returns to the original
            prop_assert_eq!(moved.resized(base, 0.0, true), current);
        }
    }
}

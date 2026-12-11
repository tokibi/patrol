//! Pane width decisions (Pane resizing in the Swift app's `PanelView`).
//!
//! Each pane owns its width, and the width of the whole panel is derived from their sum. A width is an integer number of points held in an `f64`
//! (stored as the same type as UserDefaults' `Double`). A drag amount is rounded before it is applied, so an integer base value gives an integer result
//! (a pane boundary at a fractional pixel makes the layout recompute again and again).

use serde::Deserialize;
use ts_rs::TS;

/// カード外周のchrome色の帯の幅(サイドバーの右・カードの右)
pub const CARD_INSET: f64 = 8.0;
/// 導出される全体幅の上限
pub const MAX_PANEL_WIDTH: f64 = 1680.0;

pub const SIDEBAR_DEFAULT_WIDTH: f64 = 200.0;
pub const SIDEBAR_WIDTH_RANGE: (f64, f64) = (160.0, 400.0);
pub const FEED_DEFAULT_WIDTH: f64 = 390.0;
pub const FEED_MIN_WIDTH: f64 = 300.0;
pub const ACTIVITY_DEFAULT_WIDTH: f64 = 390.0;
pub const ACTIVITY_WIDTH_RANGE: (f64, f64) = (260.0, 700.0);

/// フィードとアクティビティの間のDividerの幅
const DIVIDER_WIDTH: f64 = 1.0;

/// リサイズのハンドル。ドラッグ量は、ドラッグ開始からの累積移動量(右が正)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum PaneHandle {
    /// サイドバーとフィードの境界。隣接2ペイン間で幅を移す(全体幅は変わらない)
    SidebarFeed,
    /// フィードとアクティビティの境界。同上
    FeedActivity,
    /// ウィンドウ左端。フィードの幅だけを増減する(左へのドラッグが増)
    LeftEdge,
    /// ウィンドウ右端。フィードの幅だけを増減する(右へのドラッグが増)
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

/// ドラッグ開始時点の、動かすペイン幅の基準値。ドラッグの確定まで保持する
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragBase {
    pub handle: PaneHandle,
    pub first: f64,
    pub second: f64,
}

impl PaneWidths {
    /// 全体幅 = 各ペイン幅 + サイドバーとカードの間のchrome帯 + カード右のchrome余白
    ///   + (アクティビティ表示中はDivider1px + アクティビティ幅)。
    ///
    /// アクティビティの開閉は全体幅の増減として現れ、他ペインの幅には影響しない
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

    /// そのハンドルのドラッグの基準値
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

    /// 基準値と累積移動量から幅を決める。移動量は整数ポイントに丸め、許容範囲に収める。
    /// `activity_visible` が偽のときのフィードとアクティビティの境界は動かさない(境界が存在しない)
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
}

/// 下限を優先する(上限が下限を下回るときは下限に収める)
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
        // 上限は400だが、フィードの最小幅(300)が先に効く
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

        // 左へ: フィードは300まで(アクティビティは480)
        assert_eq!(
            current.resized(base, -999.0, true),
            widths(200.0, 300.0, 480.0)
        );
        // 右へ: アクティビティは260まで(フィードは520)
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
        // 他ペインの幅 = 200 + 8 + 1 + 390 + 8 = 607。1680 - 607 = 1073
        assert_eq!(current.resized(base, 9999.0, true).feed, 1073.0);
        // アクティビティ非表示なら他ペインは216ぶん少ない
        assert_eq!(current.resized(base, 9999.0, false).feed, 1680.0 - 216.0);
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
        // 範囲外の保存値(読み込みではクランプしない)から動かすと、許容範囲の端に収まる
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
            // 基準値は固定のため、累積移動量が0に戻れば元の幅に戻る
            prop_assert_eq!(moved.resized(base, 0.0, true), current);
        }
    }
}

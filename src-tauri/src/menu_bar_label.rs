//! The per-channel display in the menu bar (the Swift app's `MenuBarLabel.swift` and `AppController.statusItemClicked`).
//! It lines up the badge channels as icon + count and draws them as one image, the button image (a template image) of the NSStatusItem.
//! It does not show the CI failure warning icon that the Swift app put at the front (a failure is visible on each PR row).
//! It returns the X range of each channel segment together with the image. There is one button and one image,
//! so "which channel's segment was clicked" is resolved by a hit test against these ranges.
//!
//! This file holds only the layout and the interpretation of clicks (it does not depend on the OS). The drawing in AppKit is in `appkit`.
// `appkit`, which draws, is macOS only, and the functions in this file are called only from there.
// Builds for other platforms would warn about unused code, so the warning is allowed
#![cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        reason = "The `appkit` that renders is macOS-only, and the functions here are called only from it"
    )
)]

use std::ops::Range;

use patrol_core::ids::ChannelId;

#[cfg(target_os = "macos")]
pub mod appkit;

/// The gap between channel segments (pt)
pub const PART_SPACING: f64 = 6.0;
/// The gap between the icon and the count inside a segment (pt)
pub const SYMBOL_COUNT_SPACING: f64 = 2.0;
/// The height of the label image (pt)
pub const HEIGHT: f64 = 18.0;
/// The font size of the text and the icon (pt). The weight is medium
pub const FONT_SIZE: f64 = 13.0;

/// The click hit range of a channel segment (X in the image coordinate system, in pt)
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentHit {
    pub channel_id: ChannelId,
    pub range: Range<f64>,
}

/// The list of parts that make up the image (the display and the hit test use the same list, so they cannot drift apart)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartWidth {
    pub channel_id: ChannelId,
    pub width: f64,
}

/// From the width of each part, accumulates the width of the whole image and the X range of each segment
pub fn layout(parts: &[PartWidth]) -> (f64, Vec<SegmentHit>) {
    let mut hits = Vec::new();
    let mut cursor = 0.0;
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            cursor += PART_SPACING;
        }
        hits.push(SegmentHit {
            channel_id: part.channel_id,
            range: cursor..cursor + part.width,
        });
        cursor += part.width;
    }
    (cursor, hits)
}

/// Resolves the click position inside the button (X from the left edge of the button, in pt) to a channel segment.
/// Outside the ranges (the margin), it returns `None`, which means the channel selection does not change.
/// The image is centered inside the button
pub fn hit_test(
    hits: &[SegmentHit],
    image_width: f64,
    button_width: f64,
    x_in_button: f64,
) -> Option<ChannelId> {
    if image_width <= 0.0 {
        return None;
    }
    let x = x_in_button - (button_width - image_width) / 2.0;
    hits.iter()
        .find(|hit| hit.range.contains(&x))
        .map(|hit| hit.channel_id)
}

/// What a left click causes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickOutcome {
    /// Shows only this channel. `None` leaves the displayed channels as they are
    pub select: Option<ChannelId>,
    /// Toggles the panel
    pub toggle_panel: bool,
}

/// The interpretation of a left click in `statusItemClicked`.
/// A click on a segment shows only that channel, except that opening the panel from a channel it already displays
/// keeps the others displayed with it. When the panel is open and shows anything else (another channel, or several),
/// closing it would go against the intent to look at that channel, so it only switches the display scope and does not close the panel.
/// Any other click toggles the panel. `displayed` is what the panel shows before the click
pub fn resolve_click(
    clicked: Option<ChannelId>,
    displayed: &[ChannelId],
    panel_visible: bool,
) -> ClickOutcome {
    let switches_channel = panel_visible && clicked.is_some_and(|clicked| displayed != [clicked]);
    let select = clicked.filter(|clicked| panel_visible || !displayed.contains(clicked));
    ClickOutcome {
        select,
        toggle_panel: !switches_channel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(value: u128) -> ChannelId {
        ChannelId::from_u128(value)
    }

    fn part(channel_id: ChannelId, width: f64) -> PartWidth {
        PartWidth { channel_id, width }
    }

    #[test]
    fn layout_places_parts_in_a_row_with_the_spacing() {
        let parts = [part(channel(1), 30.0), part(channel(2), 24.0)];

        let (width, hits) = layout(&parts);

        assert_eq!(width, 30.0 + 6.0 + 24.0);
        assert_eq!(
            hits,
            vec![
                SegmentHit {
                    channel_id: channel(1),
                    range: 0.0..30.0
                },
                SegmentHit {
                    channel_id: channel(2),
                    range: 36.0..60.0
                },
            ]
        );
    }

    #[test]
    fn a_single_part_has_no_spacing() {
        assert_eq!(layout(&[]), (0.0, Vec::new()));
        let (width, hits) = layout(&[part(channel(1), 30.0)]);
        assert_eq!(width, 30.0);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn hit_test_resolves_the_segment_under_a_centered_image() {
        let (width, hits) = layout(&[part(channel(1), 30.0), part(channel(2), 24.0)]);
        // The button is 4 pt wider than the image on each side
        let button = width + 8.0;

        // The left edge of the image is at x=4 in the button
        assert_eq!(hit_test(&hits, width, button, 4.0), Some(channel(1)));
        assert_eq!(hit_test(&hits, width, button, 4.0 + 29.9), Some(channel(1)));
        // The end of a range is excluded. The margin between segments
        assert_eq!(hit_test(&hits, width, button, 4.0 + 30.0), None);
        assert_eq!(hit_test(&hits, width, button, 4.0 + 33.0), None);
        assert_eq!(hit_test(&hits, width, button, 4.0 + 40.0), Some(channel(2)));
        // Outside the image (the margin of the button)
        assert_eq!(hit_test(&hits, width, button, 1.0), None);
        assert_eq!(hit_test(&hits, width, button, button - 1.0), None);
        // There is no image
        assert_eq!(hit_test(&hits, 0.0, button, 10.0), None);
    }

    #[test]
    fn opening_the_panel_from_a_channel_that_is_not_displayed_selects_it() {
        let outcome = resolve_click(Some(channel(1)), &[channel(2), channel(3)], false);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: Some(channel(1)),
                toggle_panel: true
            }
        );
    }

    #[test]
    fn opening_the_panel_from_a_displayed_channel_keeps_the_displayed_channels() {
        let outcome = resolve_click(Some(channel(1)), &[channel(1), channel(2)], false);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: None,
                toggle_panel: true
            }
        );
    }

    #[test]
    fn clicking_another_channel_with_the_panel_open_only_selects() {
        let outcome = resolve_click(Some(channel(1)), &[channel(2)], true);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: Some(channel(1)),
                toggle_panel: false
            }
        );
        // Even when nothing is displayed yet, it counts as a different channel
        let outcome = resolve_click(Some(channel(1)), &[], true);
        assert!(!outcome.toggle_panel);
    }

    #[test]
    fn clicking_one_of_several_displayed_channels_narrows_to_it_and_keeps_the_panel_open() {
        let outcome = resolve_click(Some(channel(1)), &[channel(1), channel(2)], true);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: Some(channel(1)),
                toggle_panel: false
            }
        );
    }

    #[test]
    fn clicking_the_only_displayed_channel_with_the_panel_open_closes_it() {
        let outcome = resolve_click(Some(channel(1)), &[channel(1)], true);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: Some(channel(1)),
                toggle_panel: true
            }
        );
    }

    #[test]
    fn clicking_outside_the_segments_only_toggles_the_panel() {
        for visible in [false, true] {
            let outcome = resolve_click(None, &[channel(1)], visible);
            assert_eq!(
                outcome,
                ClickOutcome {
                    select: None,
                    toggle_panel: true
                }
            );
        }
    }
}

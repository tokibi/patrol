//! メニューバーのチャンネル別表示(Swift版の `MenuBarLabel.swift` と `AppController.statusItemClicked`)。
//! バッジ対象チャンネルをアイコン+件数で、CI失敗がある場合は警告アイコンを先頭に並べ、
//! NSStatusItemのボタン画像(テンプレート画像)として1枚に描く。
//! 画像と一緒に各チャンネルセグメントのX範囲を返す。ボタンは1個で画像も1枚のため、
//! 「どのチャンネルのセグメントをクリックしたか」はこの範囲へのヒットテストで解決する。
//!
//! このファイルは並べ方とクリックの解釈だけを持つ(OSに依存しない)。AppKitでの描画は `appkit`。
use std::ops::Range;

use patrol_core::ids::ChannelId;

#[cfg(target_os = "macos")]
pub mod appkit;

/// パート(警告アイコンとチャンネルセグメント)の間隔(pt)
pub const PART_SPACING: f64 = 6.0;
/// セグメント内の、アイコンと件数の間隔(pt)
pub const SYMBOL_COUNT_SPACING: f64 = 2.0;
/// ラベル画像の高さ(pt)
pub const HEIGHT: f64 = 18.0;
/// 文字とアイコンのフォントサイズ(pt)。ウェイトはmedium
pub const FONT_SIZE: f64 = 13.0;
/// CI失敗がある場合に先頭に出す警告アイコン
pub const CI_WARNING_SYMBOL: &str = "exclamationmark.triangle.fill";
/// 表示するものがない場合の既定のアイコン
pub const FALLBACK_SYMBOL: &str = "tray";

/// メニューバーに並べる1チャンネル分(アイコン+件数)。ステップ5cでコアの `BadgeSegment` に置き換える
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelSegment {
    pub channel_id: ChannelId,
    /// SFシンボルの名前
    pub symbol: String,
    pub count: usize,
}

/// ラベルの内容。ステップ5cでコアの `MenuBarState` に置き換える(同じ構成)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LabelState {
    pub segments: Vec<LabelSegment>,
    pub has_ci_failure: bool,
}

impl LabelState {
    /// 警告アイコンもセグメントもない場合は、空画像だとステータスアイテムが見えなくなるため既定アイコンを出す
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty() && !self.has_ci_failure
    }
}

/// チャンネルセグメントのクリック判定範囲(画像座標系のX、pt単位)
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentHit {
    pub channel_id: ChannelId,
    pub range: Range<f64>,
}

/// 画像を構成するパートの列挙(表示とヒットテストで同じ列挙を使い、ズレを防ぐ)。
/// `channel_id` が `None` のものは警告アイコン(クリックしてもチャンネル選択を変えない)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartWidth {
    pub channel_id: Option<ChannelId>,
    pub width: f64,
}

/// 各パートの幅から、画像全体の幅と各セグメントのX範囲を積算する
pub fn layout(parts: &[PartWidth]) -> (f64, Vec<SegmentHit>) {
    let mut hits = Vec::new();
    let mut cursor = 0.0;
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            cursor += PART_SPACING;
        }
        if let Some(channel_id) = part.channel_id {
            hits.push(SegmentHit {
                channel_id,
                range: cursor..cursor + part.width,
            });
        }
        cursor += part.width;
    }
    (cursor, hits)
}

/// ボタン内のクリック位置(ボタンの左端からのX、pt)をチャンネルセグメントに解決する。
/// 範囲外(警告アイコン・余白)は `None` = チャンネル選択を変更しない。
/// 画像はボタン内で中央寄せされる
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

/// 左クリックで起こすこと
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickOutcome {
    /// クリックされたセグメントのチャンネルを選択する
    pub select: Option<ChannelId>,
    /// パネルの表示を切り替える
    pub toggle_panel: bool,
}

/// `statusItemClicked` の左クリックの解釈。
/// セグメント上のクリックはそのチャンネルを選択する。パネルが開いた状態で別チャンネルの
/// セグメントをクリックした場合は、閉じると「見たい」意図に反するため、閉じずに表示スコープの切り替えのみを行う。
/// それ以外はパネルを切り替える
pub fn resolve_click(
    clicked: Option<ChannelId>,
    previous: Option<ChannelId>,
    panel_visible: bool,
) -> ClickOutcome {
    let switches_channel = panel_visible && clicked.is_some() && clicked != previous;
    ClickOutcome {
        select: clicked,
        toggle_panel: !switches_channel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(value: u128) -> ChannelId {
        ChannelId::from_u128(value)
    }

    fn part(channel_id: Option<ChannelId>, width: f64) -> PartWidth {
        PartWidth { channel_id, width }
    }

    #[test]
    fn layout_places_parts_in_a_row_with_the_spacing() {
        let parts = [
            part(None, 16.0),
            part(Some(channel(1)), 30.0),
            part(Some(channel(2)), 24.0),
        ];

        let (width, hits) = layout(&parts);

        assert_eq!(width, 16.0 + 6.0 + 30.0 + 6.0 + 24.0);
        assert_eq!(
            hits,
            vec![
                SegmentHit {
                    channel_id: channel(1),
                    range: 22.0..52.0
                },
                SegmentHit {
                    channel_id: channel(2),
                    range: 58.0..82.0
                },
            ]
        );
    }

    #[test]
    fn the_warning_has_no_hit_range_and_a_single_part_has_no_spacing() {
        assert_eq!(layout(&[part(None, 16.0)]), (16.0, Vec::new()));
        assert_eq!(layout(&[]), (0.0, Vec::new()));
        let (width, hits) = layout(&[part(Some(channel(1)), 30.0)]);
        assert_eq!(width, 30.0);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn hit_test_resolves_the_segment_under_a_centered_image() {
        let (width, hits) = layout(&[
            part(None, 16.0),
            part(Some(channel(1)), 30.0),
            part(Some(channel(2)), 24.0),
        ]);
        // ボタンは画像より左右に4ptずつ広い
        let button = width + 8.0;

        // 画像の左端はボタンのx=4。警告アイコンの上
        assert_eq!(hit_test(&hits, width, button, 4.0 + 5.0), None);
        // 警告とセグメントの間の余白
        assert_eq!(hit_test(&hits, width, button, 4.0 + 19.0), None);
        assert_eq!(hit_test(&hits, width, button, 4.0 + 22.0), Some(channel(1)));
        assert_eq!(hit_test(&hits, width, button, 4.0 + 51.9), Some(channel(1)));
        // 範囲の終端は含まない
        assert_eq!(hit_test(&hits, width, button, 4.0 + 52.0), None);
        assert_eq!(hit_test(&hits, width, button, 4.0 + 60.0), Some(channel(2)));
        // 画像の外(ボタンの余白)
        assert_eq!(hit_test(&hits, width, button, 1.0), None);
        assert_eq!(hit_test(&hits, width, button, button - 1.0), None);
        // 画像がない
        assert_eq!(hit_test(&hits, 0.0, button, 10.0), None);
    }

    #[test]
    fn clicking_a_segment_selects_it_and_toggles_a_closed_panel() {
        let outcome = resolve_click(Some(channel(1)), Some(channel(2)), false);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: Some(channel(1)),
                toggle_panel: true
            }
        );
    }

    #[test]
    fn clicking_another_channel_with_the_panel_open_only_selects() {
        let outcome = resolve_click(Some(channel(1)), Some(channel(2)), true);
        assert_eq!(
            outcome,
            ClickOutcome {
                select: Some(channel(1)),
                toggle_panel: false
            }
        );
        // 選択がまだない場合も、別のチャンネルとして扱う
        let outcome = resolve_click(Some(channel(1)), None, true);
        assert!(!outcome.toggle_panel);
    }

    #[test]
    fn clicking_the_selected_channel_with_the_panel_open_closes_it() {
        let outcome = resolve_click(Some(channel(1)), Some(channel(1)), true);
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
            let outcome = resolve_click(None, Some(channel(1)), visible);
            assert_eq!(
                outcome,
                ClickOutcome {
                    select: None,
                    toggle_panel: true
                }
            );
        }
    }

    #[test]
    fn an_empty_state_falls_back_to_the_default_icon() {
        assert!(LabelState::default().is_empty());
        assert!(!LabelState {
            segments: Vec::new(),
            has_ci_failure: true
        }
        .is_empty());
    }
}

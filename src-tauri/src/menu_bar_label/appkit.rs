//! メニューバーのラベルのAppKit描画。SwiftUIの `ImageRenderer` で焼いていた画像を、
//! `NSImage` のdrawing handler(SFシンボル+`NSAttributedString` の文字)で描く。
//! handlerで描くため、ステータスバーの表示先の解像度(Retinaなど)に合わせて描き直される。
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing as _, NSColor, NSFont, NSFontAttributeName,
    NSFontWeightMedium, NSForegroundColorAttributeName, NSImage,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSSize, NSString};
use patrol_core::MenuBarState;

use super::{
    is_empty, layout, PartWidth, SegmentHit, CI_WARNING_SYMBOL, FALLBACK_SYMBOL, FONT_SIZE, HEIGHT,
    SYMBOL_COUNT_SPACING,
};
use crate::appkit_symbol::symbol_image;
use crate::symbol_scheme::SymbolWeight;

/// ステータスアイテムに設定する画像と、セグメントのクリック判定範囲
pub struct Rendered {
    pub image: Retained<NSImage>,
    /// 画像の幅(pt)
    pub width: f64,
    pub hits: Vec<SegmentHit>,
}

/// 画像の中の描画物。座標は画像の左下が原点で、高さ方向は中央に寄せてある
enum Drawable {
    Symbol(Retained<NSImage>),
    Text(Retained<NSAttributedString>),
}

struct Placed {
    drawable: Drawable,
    origin: NSPoint,
    size: NSSize,
}

/// パート1つ分(警告アイコン、またはアイコン+件数)。左端を0とした配置
struct Part {
    channel_id: Option<patrol_core::ids::ChannelId>,
    width: f64,
    placed: Vec<Placed>,
}

pub fn render(state: &MenuBarState) -> Rendered {
    if is_empty(state) {
        // 初回ポーリング前(snapshotなし)やバッジ対象チャンネルが無い場合は、
        // 空画像だとステータスアイテムが見えなくなるため、既定アイコンを表示する
        let image = symbol_image(FALLBACK_SYMBOL, FONT_SIZE, SymbolWeight::Medium)
            .or_else(|| {
                NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    &NSString::from_str(FALLBACK_SYMBOL),
                    None,
                )
            })
            .unwrap_or_default();
        image.setTemplate(true);
        let width = image.size().width;
        return Rendered {
            image,
            width,
            hits: Vec::new(),
        };
    }

    let mut parts = Vec::new();
    if state.has_ci_failure {
        parts.push(symbol_part(None, CI_WARNING_SYMBOL));
    }
    for segment in &state.segments {
        parts.push(segment_part(
            segment.channel_id,
            &segment.symbol,
            segment.count,
        ));
    }

    let widths: Vec<PartWidth> = parts
        .iter()
        .map(|part| PartWidth {
            channel_id: part.channel_id,
            width: part.width,
        })
        .collect();
    let (width, hits) = layout(&widths);

    // パートを左から並べ、画像全体の座標に置き直す
    let mut cursor = 0.0;
    let mut placed = Vec::new();
    for part in parts {
        for mut item in part.placed {
            item.origin.x += cursor;
            placed.push(item);
        }
        cursor += part.width + super::PART_SPACING;
    }

    let handler = RcBlock::new(move |_rect: NSRect| -> Bool {
        for item in &placed {
            let rect = NSRect::new(item.origin, item.size);
            match &item.drawable {
                Drawable::Symbol(image) => image.drawInRect(rect),
                Drawable::Text(text) => text.drawAtPoint(item.origin),
            }
        }
        Bool::YES
    });
    let image =
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(width, HEIGHT), false, &handler);
    // テンプレート画像にすることで、ライト/ダーク・選択状態への追従をAppKitに任せる
    image.setTemplate(true);
    Rendered { image, width, hits }
}

/// アイコンだけのパート
fn symbol_part(channel_id: Option<patrol_core::ids::ChannelId>, symbol: &str) -> Part {
    let mut placed = Vec::new();
    let mut width = 0.0;
    if let Some(image) = symbol_image(symbol, FONT_SIZE, SymbolWeight::Medium) {
        let size = image.size();
        width = size.width;
        placed.push(centered(Drawable::Symbol(image), 0.0, size));
    }
    Part {
        channel_id,
        width,
        placed,
    }
}

/// アイコン、2pt、件数の順に並べたセグメント。件数は0でも表示する
fn segment_part(channel_id: patrol_core::ids::ChannelId, symbol: &str, count: usize) -> Part {
    let mut part = symbol_part(Some(channel_id), symbol);
    let text = count_text(&count.to_string());
    let measured = text.size();
    // SwiftUIのTextの幅は2x画素(0.5pt)単位に切り上げられるため、同じ幅にそろえる
    let size = NSSize::new((measured.width * 2.0).ceil() / 2.0, measured.height);
    let x = part.width + SYMBOL_COUNT_SPACING;
    part.placed.push(centered(Drawable::Text(text), x, size));
    part.width = x + size.width;
    part
}

/// 高さ方向を画像の中央に置く(SwiftUIのHStackは子を中央揃えにする)
fn centered(drawable: Drawable, x: f64, size: NSSize) -> Placed {
    Placed {
        drawable,
        origin: NSPoint::new(x, (HEIGHT - size.height) / 2.0),
        size,
    }
}

/// 13ptのmediumのシステムフォントの黒(テンプレート画像のため色はアルファの形だけが使われる)
fn count_text(text: &str) -> Retained<NSAttributedString> {
    use objc2::AllocAnyThread;
    // SAFETY: AppKitが定義するキーと定数の読み出し
    let (font_key, color_key, weight) = unsafe {
        (
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSFontWeightMedium,
        )
    };
    let font = NSFont::systemFontOfSize_weight(FONT_SIZE, weight);
    let color = NSColor::blackColor();
    let font: &AnyObject = &font;
    let color: &AnyObject = &color;
    let attributes = NSDictionary::from_slices(&[font_key, color_key], &[font, color]);
    // SAFETY: キーはNSAttributedStringのキーで、値はそれぞれNSFontとNSColor
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attributes),
        )
    }
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSGraphicsContext};
    use patrol_core::ids::ChannelId;

    use super::*;
    use crate::menu_bar_label::PART_SPACING;
    use patrol_core::MenuBarSegment;

    fn segment(id: u128, symbol: &str, count: usize) -> MenuBarSegment {
        MenuBarSegment {
            channel_id: ChannelId::from_u128(id),
            symbol: symbol.to_owned(),
            count,
        }
    }

    /// 画像を2xのビットマップに描き、(幅, 高さ, 不透明な画素の数, PNG)を返す
    fn rasterize(image: &NSImage) -> (usize, usize, usize, Vec<u8>) {
        use objc2::AllocAnyThread;
        let size = image.size();
        let (width, height) = ((size.width * 2.0) as isize, (size.height * 2.0) as isize);
        // SAFETY: planesにnullを渡すとAppKitが領域を確保する
        let representation = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                width,
                height,
                8,
                4,
                true,
                false,
                objc2_app_kit::NSDeviceRGBColorSpace,
                0,
                0,
            )
        }
        .unwrap();
        let context =
            NSGraphicsContext::graphicsContextWithBitmapImageRep(&representation).unwrap();
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        image.drawInRect(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(width as f64, height as f64),
        ));
        NSGraphicsContext::restoreGraphicsState_class();
        // SAFETY: bitmapDataは画素の領域を指し、その大きさは bytesPerRow * height
        let opaque = unsafe {
            let data = std::slice::from_raw_parts(
                representation.bitmapData(),
                representation.bytesPerRow() as usize * height as usize,
            );
            data.chunks(4).filter(|pixel| pixel[3] > 128).count()
        };
        // SAFETY: プロパティは空の辞書
        let png = unsafe {
            representation.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }
        .unwrap()
        .to_vec();
        (width as usize, height as usize, opaque, png)
    }

    #[test]
    fn the_label_is_an_18pt_template_image_with_a_hit_range_per_segment() {
        let state = MenuBarState {
            segments: vec![segment(1, "tray.full", 3), segment(2, "eye", 12)],
            has_ci_failure: true,
        };

        let rendered = render(&state);

        assert!(rendered.image.isTemplate());
        assert_eq!(rendered.image.size().height, 18.0);
        assert_eq!(rendered.image.size().width, rendered.width);
        // 警告アイコンにはヒット範囲がなく、セグメントは左から並ぶ
        let [first, second] = rendered.hits.as_slice() else {
            panic!("セグメントの数だけ範囲がある: {:?}", rendered.hits);
        };
        assert_eq!(first.channel_id, ChannelId::from_u128(1));
        assert!(first.range.start > PART_SPACING);
        assert_eq!(second.range.start, first.range.end + PART_SPACING);
        assert_eq!(second.range.end, rendered.width);
    }

    #[test]
    fn the_layout_stays_on_the_half_point_grid_like_swiftui() {
        let rendered = render(&MenuBarState {
            segments: vec![segment(1, "tray.full", 3), segment(2, "eye", 12)],
            has_ci_failure: true,
        });
        assert_eq!(rendered.width * 2.0, (rendered.width * 2.0).round());
        for hit in &rendered.hits {
            assert_eq!(hit.range.end * 2.0, (hit.range.end * 2.0).round());
        }
    }

    #[test]
    fn a_two_digit_count_is_wider_than_a_one_digit_count() {
        let width = |count| {
            render(&MenuBarState {
                segments: vec![segment(1, "tray.full", count)],
                has_ci_failure: false,
            })
            .width
        };
        assert!(width(12) > width(3));
    }

    #[test]
    fn the_drawing_handler_paints_the_symbols_and_the_counts() {
        let rendered = render(&MenuBarState {
            segments: vec![segment(1, "tray.full", 3)],
            has_ci_failure: true,
        });
        let (width, height, opaque, png) = rasterize(&rendered.image);
        assert_eq!(height, 36);
        assert!(width > 40);
        assert!(opaque > 100, "描かれた画素が少ない: {opaque}");
        if let Ok(path) = std::env::var("PATROL_TEST_PNG_DIR") {
            std::fs::write(format!("{path}/label.png"), png).unwrap();
        }
    }

    #[test]
    fn an_empty_state_draws_the_fallback_symbol_without_hit_ranges() {
        let rendered = render(&MenuBarState {
            segments: Vec::new(),
            has_ci_failure: false,
        });

        assert!(rendered.hits.is_empty());
        assert!(rendered.width > 8.0);
        assert!(rendered.image.isTemplate());
        assert!(rasterize(&rendered.image).2 > 20);
    }

    #[test]
    fn an_unknown_symbol_keeps_the_count_and_takes_no_width() {
        let known = render(&MenuBarState {
            segments: vec![segment(1, "tray.full", 3)],
            has_ci_failure: false,
        });
        let unknown = render(&MenuBarState {
            segments: vec![segment(1, "no.such.symbol", 3)],
            has_ci_failure: false,
        });
        assert!(unknown.width < known.width);
        assert!(unknown.width > SYMBOL_COUNT_SPACING);
    }
}

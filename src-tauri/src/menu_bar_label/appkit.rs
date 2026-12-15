//! The AppKit drawing of the menu bar label. It draws, with the `NSImage` drawing handler (SF Symbols + `NSAttributedString` text),
//! the image that the Swift app baked with SwiftUI's `ImageRenderer`.
//! Because the handler draws, the image is redrawn to match the resolution of the status bar's display (Retina and so on).
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing as _, NSColor, NSFont, NSFontAttributeName,
    NSFontWeightMedium, NSForegroundColorAttributeName, NSImage,
};
use objc2_foundation::{
    NSAttributedString, NSData, NSDictionary, NSPoint, NSRect, NSSize, NSString,
};
use patrol_core::MenuBarState;

use super::{layout, PartWidth, SegmentHit, FONT_SIZE, HEIGHT, SYMBOL_COUNT_SPACING};
use crate::appkit_symbol::symbol_image;
use crate::symbol_scheme::SymbolWeight;

/// The image to set on the status item, and the click hit ranges of the segments
pub struct Rendered {
    pub image: Retained<NSImage>,
    /// The width of the image (pt)
    pub width: f64,
    pub hits: Vec<SegmentHit>,
}

/// The drawn items inside the image. The origin of the coordinates is the lower left of the image, and the items are centered vertically
enum Drawable {
    Symbol(Retained<NSImage>),
    Text(Retained<NSAttributedString>),
}

struct Placed {
    drawable: Drawable,
    origin: NSPoint,
    size: NSSize,
}

/// One part (the channel icon + count). The layout with the left edge as 0
struct Part {
    channel_id: patrol_core::ids::ChannelId,
    width: f64,
    placed: Vec<Placed>,
}

pub fn render(state: &MenuBarState) -> Rendered {
    if state.segments.is_empty() {
        // Before the first polling (no snapshot) or when there is no badge channel,
        // an empty image would make the status item invisible, so it shows the logo
        let image = logo_image().unwrap_or_default();
        image.setTemplate(true);
        let width = image.size().width;
        return Rendered {
            image,
            width,
            hits: Vec::new(),
        };
    }

    let parts: Vec<Part> = state
        .segments
        .iter()
        .map(|segment| segment_part(segment.channel_id, &segment.symbol, segment.count))
        .collect();

    let widths: Vec<PartWidth> = parts
        .iter()
        .map(|part| PartWidth {
            channel_id: part.channel_id,
            width: part.width,
        })
        .collect();
    let (width, hits) = layout(&widths);

    // Lines up the parts from the left and moves them into the coordinates of the whole image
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
    // Making it a template image leaves following light/dark and the selected state to AppKit
    image.setTemplate(true);
    Rendered { image, width, hits }
}

/// The app's logo as a square image of the label's height. The file is the same template image that the tray starts with.
/// Its pixels are more than 2x the size in pt, so it stays sharp on a Retina display
fn logo_image() -> Option<Retained<NSImage>> {
    use objc2::AllocAnyThread;
    let data = NSData::with_bytes(include_bytes!("../../icons/tray.png"));
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    image.setSize(NSSize::new(HEIGHT, HEIGHT));
    Some(image)
}

/// A segment laid out as icon, 2 pt, then count. The count is shown even when it is 0.
/// With an unknown symbol name, the icon takes no width
fn segment_part(channel_id: patrol_core::ids::ChannelId, symbol: &str, count: usize) -> Part {
    let mut placed = Vec::new();
    let mut icon_width = 0.0;
    if let Some(image) = symbol_image(symbol, FONT_SIZE, SymbolWeight::Medium) {
        let size = image.size();
        icon_width = size.width;
        placed.push(centered(Drawable::Symbol(image), 0.0, size));
    }
    let text = count_text(&count.to_string());
    let measured = text.size();
    // SwiftUI rounds the width of a Text up to units of 2x pixels (0.5 pt), so this rounds the same way
    let size = NSSize::new((measured.width * 2.0).ceil() / 2.0, measured.height);
    let x = icon_width + SYMBOL_COUNT_SPACING;
    placed.push(centered(Drawable::Text(text), x, size));
    Part {
        channel_id,
        width: x + size.width,
        placed,
    }
}

/// Centers vertically in the image (SwiftUI's HStack centers its children)
fn centered(drawable: Drawable, x: f64, size: NSSize) -> Placed {
    Placed {
        drawable,
        origin: NSPoint::new(x, (HEIGHT - size.height) / 2.0),
        size,
    }
}

/// Black in the 13 pt medium system font (the image is a template image, so only the shape of the alpha is used, not the color)
fn count_text(text: &str) -> Retained<NSAttributedString> {
    use objc2::AllocAnyThread;
    // SAFETY: reads keys and constants that AppKit defines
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
    // SAFETY: the keys are NSAttributedString keys, and the values are an NSFont and an NSColor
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

    /// Draws the image into a 2x bitmap and returns (width, height, number of opaque pixels, PNG)
    fn rasterize(image: &NSImage) -> (usize, usize, usize, Vec<u8>) {
        use objc2::AllocAnyThread;
        let size = image.size();
        let (width, height) = ((size.width * 2.0) as isize, (size.height * 2.0) as isize);
        // SAFETY: when `planes` is null, AppKit allocates the buffer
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
        // SAFETY: bitmapData points to the pixel buffer, and its size is bytesPerRow * height
        let opaque = unsafe {
            let data = std::slice::from_raw_parts(
                representation.bitmapData(),
                representation.bytesPerRow() as usize * height as usize,
            );
            data.chunks(4).filter(|pixel| pixel[3] > 128).count()
        };
        // SAFETY: the properties are an empty dictionary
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
        };

        let rendered = render(&state);

        assert!(rendered.image.isTemplate());
        assert_eq!(rendered.image.size().height, 18.0);
        assert_eq!(rendered.image.size().width, rendered.width);
        // The segments line up from the left edge
        let [first, second] = rendered.hits.as_slice() else {
            panic!("セグメントの数だけ範囲がある: {:?}", rendered.hits);
        };
        assert_eq!(first.channel_id, ChannelId::from_u128(1));
        assert_eq!(first.range.start, 0.0);
        assert_eq!(second.range.start, first.range.end + PART_SPACING);
        assert_eq!(second.range.end, rendered.width);
    }

    #[test]
    fn the_layout_stays_on_the_half_point_grid_like_swiftui() {
        let rendered = render(&MenuBarState {
            segments: vec![segment(1, "tray.full", 3), segment(2, "eye", 12)],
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
            })
            .width
        };
        assert!(width(12) > width(3));
    }

    #[test]
    fn the_drawing_handler_paints_the_symbols_and_the_counts() {
        let rendered = render(&MenuBarState {
            segments: vec![segment(1, "tray.full", 3)],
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
    fn an_empty_state_draws_the_logo_without_hit_ranges() {
        let rendered = render(&MenuBarState {
            segments: Vec::new(),
        });

        assert!(rendered.hits.is_empty());
        assert!(rendered.image.isTemplate());
        // The logo is a square of the label's height. The symbol it replaced was wider than tall
        assert_eq!(rendered.image.size().width, 18.0);
        assert_eq!(rendered.image.size().height, 18.0);
        assert_eq!(rendered.width, 18.0);
        // The logo covers about a third of its square
        let (width, height, opaque, _) = rasterize(&rendered.image);
        assert_eq!((width, height), (36, 36));
        assert!(opaque > 200, "描かれた画素が少ない: {opaque}");
    }

    #[test]
    fn an_unknown_symbol_keeps_the_count_and_takes_no_width() {
        let known = render(&MenuBarState {
            segments: vec![segment(1, "tray.full", 3)],
        });
        let unknown = render(&MenuBarState {
            segments: vec![segment(1, "no.such.symbol", 3)],
        });
        assert!(unknown.width < known.width);
        assert!(unknown.width > SYMBOL_COUNT_SPACING);
    }
}

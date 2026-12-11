//! Fetches SF Symbols from AppKit. The menu bar label and the `patrol-symbol` scheme for the WebView share it.
//! The app does not bundle the images (licensing), so it gets them from the running system with `NSImage(systemSymbolName:)`.
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSFontWeight,
    NSFontWeightBlack, NSFontWeightBold, NSFontWeightHeavy, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSFontWeightThin, NSFontWeightUltraLight,
    NSGraphicsContext, NSImage, NSImageSymbolConfiguration, NSImageSymbolScale,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

use crate::symbol_scheme::SymbolWeight;

fn font_weight(weight: SymbolWeight) -> NSFontWeight {
    // SAFETY: reads a constant that AppKit defines
    unsafe {
        match weight {
            SymbolWeight::UltraLight => NSFontWeightUltraLight,
            SymbolWeight::Thin => NSFontWeightThin,
            SymbolWeight::Light => NSFontWeightLight,
            SymbolWeight::Regular => NSFontWeightRegular,
            SymbolWeight::Medium => NSFontWeightMedium,
            SymbolWeight::Semibold => NSFontWeightSemibold,
            SymbolWeight::Bold => NSFontWeightBold,
            SymbolWeight::Heavy => NSFontWeightHeavy,
            SymbolWeight::Black => NSFontWeightBlack,
        }
    }
}

/// The symbol at the given font size (pt) and weight. A name that does not exist gives `None`.
/// The scale is the default, medium (the same as SwiftUI's `Image(systemName:)`)
pub fn symbol_image(name: &str, size: f64, weight: SymbolWeight) -> Option<Retained<NSImage>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    let configuration = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
        size,
        font_weight(weight),
        NSImageSymbolScale::Medium,
    );
    image.imageWithSymbolConfiguration(&configuration)
}

/// Renders the symbol as a PNG with a transparent background at pixel density `scale`. The pixel count is the size of `symbol_image` (pt) times `scale`.
/// The color is black (the WebView uses only the alpha as a mask)
pub fn render_png(name: &str, size: f64, weight: SymbolWeight, scale: u32) -> Option<Vec<u8>> {
    let image = symbol_image(name, size, weight)?;
    let points = image.size();
    let factor = f64::from(scale);
    let width = (points.width * factor).ceil();
    let height = (points.height * factor).ceil();
    if width < 1.0 || height < 1.0 {
        return None;
    }

    let representation = bitmap(width as isize, height as isize)?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&representation)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    // Draws into a rect that matches the pixel count exactly (the image is enlarged slightly by the ceil rounding)
    image.drawInRect(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width, height),
    ));
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();

    // SAFETY: the properties are an empty dictionary
    let data = unsafe {
        representation
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(data.to_vec())
}

fn bitmap(width: isize, height: isize) -> Option<Retained<NSBitmapImageRep>> {
    use objc2::AllocAnyThread;
    // SAFETY: when `planes` is null, AppKit allocates the pixel buffer. The other arguments are the standard values for 32-bit RGBA
    unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
}

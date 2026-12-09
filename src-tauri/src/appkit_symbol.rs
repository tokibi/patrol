//! SFシンボルをAppKitから取り出す(メニューバーのラベルと、WebView向けの `patrol-symbol` スキームが共有する)。
//! 画像はアプリに同梱しない(ライセンス)ため、実行中のシステムから `NSImage(systemSymbolName:)` で得る。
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
    // SAFETY: AppKitが定義する定数の読み出し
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

/// フォントサイズ(pt)とウェイトを指定したシンボル。存在しない名前は `None`。
/// スケールは既定のmedium(SwiftUIの `Image(systemName:)` と同じ)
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

/// シンボルを、画素密度 `scale` の透明背景のPNGにする。大きさは `symbol_image` のサイズ(pt)に `scale` を掛けた画素数。
/// 色は黒(WebViewではアルファだけをマスクとして使う)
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
    // 画素数ぴったりの矩形へ描く(ceilで切り上げた分、画像がわずかに拡大される)
    image.drawInRect(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width, height),
    ));
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();

    // SAFETY: プロパティは空の辞書
    let data = unsafe {
        representation
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(data.to_vec())
}

fn bitmap(width: isize, height: isize) -> Option<Retained<NSBitmapImageRep>> {
    use objc2::AllocAnyThread;
    // SAFETY: planesにnullを渡すと、AppKitが画素の領域を確保する。他の引数は32ビットRGBAの標準的な指定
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

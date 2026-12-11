//! OSの優先言語から、パネル・通知・初期データの言語(`Locale`)を決める。
//! 優先言語の並びから対応する言語を選ぶ規則はコア(`Locale::from_preferred_languages`)にあり、
//! ここは `NSLocale.preferredLanguages` を読むだけ。macOS以外は英語

use patrol_core::locale::Locale;

/// 起動時に1回呼ぶ
pub fn current() -> Locale {
    let tags = preferred_languages();
    let locale = Locale::from_preferred_languages(&tags);
    eprintln!("[patrol] OSの優先言語: {tags:?} → {locale:?}");
    locale
}

#[cfg(target_os = "macos")]
fn preferred_languages() -> Vec<String> {
    use objc2_foundation::NSLocale;

    NSLocale::preferredLanguages()
        .iter()
        .map(|tag| tag.to_string())
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn preferred_languages() -> Vec<String> {
    Vec::new()
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn the_os_reports_at_least_one_preferred_language() {
        let tags = preferred_languages();
        assert!(!tags.is_empty());
        assert!(tags.iter().all(|tag| !tag.is_empty()), "{tags:?}");
    }
}

//! Decides the language (`Locale`) of the panel, notifications and initial data from the OS's preferred languages.
//! The rule that picks a supported language from the list of preferred languages lives in the core (`Locale::from_preferred_languages`),
//! and this code only reads `NSLocale.preferredLanguages`. On platforms other than macOS, it is English

use patrol_core::locale::Locale;

/// Called once at startup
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

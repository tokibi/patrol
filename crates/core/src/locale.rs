//! Choice of the language of the screen, notifications and initial data.
//!
//! The core has no text. It holds only the language choice (persisted state) and the result decided from the OS language, and
//! the text is decided per language by the UI (catalogs) and the shell (notifications, menus, names of initial data).

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kv_store::KeyValueStore;

/// The language of the screen, notifications and initial data
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum Locale {
    En,
    Ja,
}

impl Locale {
    /// The first supported language among the OS preferred languages (BCP 47 tags, in priority order). English if none is supported.
    /// As macOS does when it picks a bundle's localization, skips an unsupported language and looks at the next
    pub fn from_preferred_languages<S: AsRef<str>>(tags: &[S]) -> Self {
        tags.iter()
            .find_map(|tag| {
                let tag = tag.as_ref();
                let primary = tag.split(['-', '_']).next().unwrap_or(tag);
                if primary.eq_ignore_ascii_case("en") {
                    Some(Self::En)
                } else if primary.eq_ignore_ascii_case("ja") {
                    Some(Self::Ja)
                } else {
                    None
                }
            })
            .unwrap_or(Self::En)
    }
}

/// The language chosen in the settings. `System` follows the OS preferred language
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    En,
    Ja,
}

impl Language {
    pub fn resolve(self, system: Locale) -> Locale {
        match self {
            Self::System => system,
            Self::En => Locale::En,
            Self::Ja => Locale::Ja,
        }
    }
}

/// Persistence of the language choice. The value is a JSON string (`"system"` / `"en"` / `"ja"`).
/// The Swift version has no such key, so it is not imported
pub struct LanguageStore {
    store: Arc<dyn KeyValueStore>,
}

impl LanguageStore {
    const KEY: &'static str = "language";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// Not stored, `null`, and unreadable values are `System`
    pub fn load(&self) -> Language {
        self.store
            .get(Self::KEY)
            .and_then(|json| serde_json::from_str::<Language>(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, language: Language) {
        if let Ok(json) = serde_json::to_string(&language) {
            self.store.set(Self::KEY, &json);
        }
    }
}

/// The names of the channels and queries created on first launch. The shell passes the text for each language
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialNames {
    pub default_channel: String,
    pub muted_channel: String,
    pub review_requests: String,
    pub my_pull_requests: String,
    pub assigned_issues: String,
}

#[cfg(test)]
mod tests {
    use crate::kv_store::MemoryStore;

    use super::*;

    #[test]
    fn the_first_supported_preferred_language_wins() {
        let cases: [(&[&str], Locale); 8] = [
            (&["ja-JP"], Locale::Ja),
            (&["en-US", "ja-JP"], Locale::En),
            (&["fr-FR", "ja-JP"], Locale::Ja),
            (&["fr"], Locale::En),
            (&[], Locale::En),
            (&["JA"], Locale::Ja),
            (&["ja_JP"], Locale::Ja),
            (&["jaa-JP", "ja"], Locale::Ja),
        ];
        for (tags, expected) in cases {
            assert_eq!(Locale::from_preferred_languages(tags), expected, "{tags:?}");
        }
    }

    #[test]
    fn a_language_resolves_against_the_system_locale() {
        assert_eq!(Language::System.resolve(Locale::Ja), Locale::Ja);
        assert_eq!(Language::System.resolve(Locale::En), Locale::En);
        assert_eq!(Language::En.resolve(Locale::Ja), Locale::En);
        assert_eq!(Language::Ja.resolve(Locale::En), Locale::Ja);
    }

    #[test]
    fn the_language_round_trips_through_the_store() {
        let store = Arc::new(MemoryStore::new());
        let languages = LanguageStore::new(store.clone());
        assert_eq!(languages.load(), Language::System);
        for language in [Language::En, Language::Ja, Language::System] {
            languages.save(language);
            assert_eq!(LanguageStore::new(store.clone()).load(), language);
        }
        languages.save(Language::Ja);
        assert_eq!(store.get("language").as_deref(), Some("\"ja\""));
    }

    #[test]
    fn an_unreadable_value_means_system() {
        for value in ["null", "\"fr\"", "3", "not json"] {
            let store = Arc::new(MemoryStore::new());
            store.set("language", value);
            assert_eq!(
                LanguageStore::new(store).load(),
                Language::System,
                "{value}"
            );
        }
    }
}

//! 画面・通知・初期データの言語の選択。
//!
//! コアは文言を持たない。言語の選択(永続化する状態)と、OSの言語から決めた結果だけを持ち、
//! 文言はUI(カタログ)とシェル(通知、メニュー、初期データの名前)が言語ごとに決める。

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kv_store::KeyValueStore;

/// 画面、通知、初期データの言語
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum Locale {
    En,
    Ja,
}

impl Locale {
    /// OSの優先言語(BCP 47 のタグ、優先順)のうち、対応する最初の言語。どれも対応していなければ英語。
    /// macOSがバンドルのローカライズを選ぶのと同じく、対応しない言語は飛ばして次の言語を見る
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

/// 設定画面で選ぶ言語。`System` はOSの優先言語に従う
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

/// 言語の選択の永続化。値はJSON文字列(`"system"` / `"en"` / `"ja"`)。
/// Swift版にはないキーのため、取り込みの対象にはしない
pub struct LanguageStore {
    store: Arc<dyn KeyValueStore>,
}

impl LanguageStore {
    const KEY: &'static str = "language";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// 未保存・`null`・読めない値は `System`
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

/// 初回起動時に作るチャンネルとクエリの名前。文言はシェルが言語ごとに渡す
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

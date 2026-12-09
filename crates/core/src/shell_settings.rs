//! シェルが適用する設定(ログイン時の自動起動とグローバルショートカット)の永続化。
//!
//! 適用はシェルが行う(`Effect::SetLaunchAtLogin` / `Effect::RegisterShortcut`)。コアは値を保存し、
//! `ViewState` に出すだけで、OSへの登録の成否は知らない。
//! ショートカットは、Swift版が使う KeyboardShortcuts ライブラリと同じキー・同じ形式で保存する
//! (値は `{"carbonKeyCode":117,"carbonModifiers":4096}` のJSONを文字列として保存したもの)。
//! UserDefaultsの値をキーごとにコピーするだけで取り込めるようにするため。

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kv_store::KeyValueStore;

/// グローバルショートカット。値はCarbonのキーコードと修飾キー(KeyboardShortcutsの保存形式)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct Shortcut {
    pub carbon_key_code: u32,
    pub carbon_modifiers: u32,
}

pub struct ShellSettings {
    store: Arc<dyn KeyValueStore>,
    pub launch_at_login: bool,
    pub shortcut: Option<Shortcut>,
}

impl ShellSettings {
    const LAUNCH_AT_LOGIN_KEY: &'static str = "launchAtLogin";
    const SHORTCUT_KEY: &'static str = "KeyboardShortcuts_togglePopover";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        let launch_at_login = store
            .get(Self::LAUNCH_AT_LOGIN_KEY)
            .and_then(|json| serde_json::from_str::<bool>(&json).ok())
            .unwrap_or(false);
        let shortcut = store
            .get(Self::SHORTCUT_KEY)
            .and_then(|json| serde_json::from_str::<Option<String>>(&json).ok())
            .flatten()
            .and_then(|text| serde_json::from_str::<Shortcut>(&text).ok());
        Self {
            store,
            launch_at_login,
            shortcut,
        }
    }

    pub fn set_launch_at_login(&mut self, enabled: bool) {
        self.launch_at_login = enabled;
        self.store.set(
            Self::LAUNCH_AT_LOGIN_KEY,
            if enabled { "true" } else { "false" },
        );
    }

    /// 解除(`None`)はJSONの `null` で書く(`KeyValueStore` にはキーの削除がない)
    pub fn set_shortcut(&mut self, shortcut: Option<Shortcut>) {
        self.shortcut = shortcut;
        let value = shortcut
            .and_then(|shortcut| serde_json::to_string(&shortcut).ok())
            .and_then(|inner| serde_json::to_string(&inner).ok())
            .unwrap_or_else(|| "null".to_owned());
        self.store.set(Self::SHORTCUT_KEY, &value);
    }
}

#[cfg(test)]
mod tests {
    use crate::kv_store::MemoryStore;

    use super::*;

    fn shortcut() -> Shortcut {
        Shortcut {
            carbon_key_code: 117,
            carbon_modifiers: 4096,
        }
    }

    #[test]
    fn defaults_are_off_and_unset() {
        let settings = ShellSettings::new(Arc::new(MemoryStore::new()));

        assert!(!settings.launch_at_login);
        assert_eq!(settings.shortcut, None);
    }

    #[test]
    fn values_are_persisted_and_read_back() {
        let store = Arc::new(MemoryStore::new());
        let mut settings = ShellSettings::new(store.clone());

        settings.set_launch_at_login(true);
        settings.set_shortcut(Some(shortcut()));

        let reloaded = ShellSettings::new(store.clone());
        assert!(reloaded.launch_at_login);
        assert_eq!(reloaded.shortcut, Some(shortcut()));
        assert_eq!(store.get("launchAtLogin").as_deref(), Some("true"));
    }

    #[test]
    fn the_shortcut_uses_the_keyboard_shortcuts_format() {
        let store = Arc::new(MemoryStore::new());
        let mut settings = ShellSettings::new(store.clone());

        settings.set_shortcut(Some(shortcut()));

        // UserDefaultsの文字列値をそのままコピーしたものと同じ(JSON文字列の中にJSONがある)
        assert_eq!(
            store.get("KeyboardShortcuts_togglePopover").as_deref(),
            Some(r#""{\"carbonKeyCode\":117,\"carbonModifiers\":4096}""#)
        );
    }

    #[test]
    fn a_value_copied_from_user_defaults_is_read() {
        let store = Arc::new(MemoryStore::new());
        store.set(
            "KeyboardShortcuts_togglePopover",
            r#""{\"carbonKeyCode\":35,\"carbonModifiers\":2304}""#,
        );

        let settings = ShellSettings::new(store);

        assert_eq!(
            settings.shortcut,
            Some(Shortcut {
                carbon_key_code: 35,
                carbon_modifiers: 2304
            })
        );
    }

    #[test]
    fn clearing_the_shortcut_writes_null_which_reads_as_unset() {
        let store = Arc::new(MemoryStore::new());
        let mut settings = ShellSettings::new(store.clone());
        settings.set_shortcut(Some(shortcut()));

        settings.set_shortcut(None);

        assert_eq!(
            store.get("KeyboardShortcuts_togglePopover").as_deref(),
            Some("null")
        );
        assert_eq!(ShellSettings::new(store).shortcut, None);
    }

    #[test]
    fn broken_values_are_treated_as_unset() {
        let store = Arc::new(MemoryStore::new());
        store.set("KeyboardShortcuts_togglePopover", r#""not json""#);
        store.set("launchAtLogin", "\"yes\"");

        let settings = ShellSettings::new(store);

        assert_eq!(settings.shortcut, None);
        assert!(!settings.launch_at_login);
    }
}

//! Persistence of the settings the shell applies.
//!
//! The shell does the applying. The core stores the values
//! and exposes them in `ViewState`, and it does not know whether registering with the OS succeeded.
//! The shortcut is stored under the same key and in the same format as the KeyboardShortcuts library the Swift app uses
//! (the value is the JSON `{"carbonKeyCode":117,"carbonModifiers":4096}` stored as a string).
//! This lets the values be imported just by copying the UserDefaults values key by key.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kv_store::KeyValueStore;

/// The global shortcut. The value is a Carbon key code and modifier keys (the KeyboardShortcuts stored format)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct Shortcut {
    pub carbon_key_code: u32,
    pub carbon_modifiers: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum WindowStyle {
    /// Opens above other windows from the menu bar and closes when the user clicks elsewhere. No Dock icon
    #[default]
    Floating,
    /// A regular window with a Dock icon and the app menu
    Standard,
}

pub struct ShellSettings {
    store: Arc<dyn KeyValueStore>,
    pub launch_at_login: bool,
    pub shortcut: Option<Shortcut>,
    pub window_style: WindowStyle,
}

impl ShellSettings {
    const LAUNCH_AT_LOGIN_KEY: &'static str = "launchAtLogin";
    const SHORTCUT_KEY: &'static str = "KeyboardShortcuts_togglePopover";
    const WINDOW_STYLE_KEY: &'static str = "windowStyle";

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
        let window_style = store
            .get(Self::WINDOW_STYLE_KEY)
            .and_then(|json| serde_json::from_str::<WindowStyle>(&json).ok())
            .unwrap_or_default();
        Self {
            store,
            launch_at_login,
            shortcut,
            window_style,
        }
    }

    pub fn set_window_style(&mut self, style: WindowStyle) {
        self.window_style = style;
        if let Ok(json) = serde_json::to_string(&style) {
            self.store.set(Self::WINDOW_STYLE_KEY, &json);
        }
    }

    pub fn set_launch_at_login(&mut self, enabled: bool) {
        self.launch_at_login = enabled;
        self.store.set(
            Self::LAUNCH_AT_LOGIN_KEY,
            if enabled { "true" } else { "false" },
        );
    }

    /// Clearing (`None`) is written as JSON `null` (`KeyValueStore` cannot delete a key)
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

        // The same as copying a UserDefaults string value as it is (JSON inside a JSON string)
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
    fn the_window_style_defaults_to_floating() {
        let settings = ShellSettings::new(Arc::new(MemoryStore::new()));

        assert_eq!(settings.window_style, WindowStyle::Floating);
    }

    #[test]
    fn the_window_style_is_persisted_as_a_json_string_and_read_back() {
        let store = Arc::new(MemoryStore::new());
        let mut settings = ShellSettings::new(store.clone());

        settings.set_window_style(WindowStyle::Standard);

        assert_eq!(store.get("windowStyle").as_deref(), Some("\"standard\""));
        assert_eq!(
            ShellSettings::new(store.clone()).window_style,
            WindowStyle::Standard
        );
        settings.set_window_style(WindowStyle::Floating);
        assert_eq!(store.get("windowStyle").as_deref(), Some("\"floating\""));
    }

    #[test]
    fn a_broken_window_style_falls_back_to_floating() {
        let store = Arc::new(MemoryStore::new());
        store.set("windowStyle", "\"panel\"");
        assert_eq!(
            ShellSettings::new(store.clone()).window_style,
            WindowStyle::Floating
        );

        store.set("windowStyle", "7");
        assert_eq!(
            ShellSettings::new(store).window_style,
            WindowStyle::Floating
        );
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

//! The key table for the global shortcut. Puts the mapping between Carbon virtual key codes (`kVK_*`, the KeyboardShortcuts stored format) and
//! the browser's `KeyboardEvent.code` in this one place.
//!
//! - The settings screen's recorder passes the pressed key as a `KeyboardEvent.code` and modifier keys. The core turns it into a Carbon `Shortcut`
//! - The shell converts a stored `Shortcut` only to the plugin's `Code` / `Modifiers` (`code` can be parsed as a `Code`)
//! - The notation shown on screen (such as ⌥⌘P) is also decided here

use serde::Deserialize;
use ts_rs::TS;

use crate::shell_settings::Shortcut;

/// The Carbon modifier key bits (`cmdKey` and so on)
pub const CARBON_COMMAND: u32 = 1 << 8;
pub const CARBON_SHIFT: u32 = 1 << 9;
pub const CARBON_OPTION: u32 = 1 << 11;
pub const CARBON_CONTROL: u32 = 1 << 12;

/// The order used for display (⌃⌥⇧⌘, the same as KeyboardShortcuts)
const MODIFIER_GLYPHS: [(u32, &str); 4] = [
    (CARBON_CONTROL, "⌃"),
    (CARBON_OPTION, "⌥"),
    (CARBON_SHIFT, "⇧"),
    (CARBON_COMMAND, "⌘"),
];

/// The mapping between Carbon virtual key codes and `KeyboardEvent.code`.
/// All the keys the plugin (global-hotkey) can register on macOS, except modifier keys and lock keys.
/// A key not in the table is neither recorded nor registered
const KEYS: [(u32, &str); 102] = [
    (0, "KeyA"),
    (1, "KeyS"),
    (2, "KeyD"),
    (3, "KeyF"),
    (4, "KeyH"),
    (5, "KeyG"),
    (6, "KeyZ"),
    (7, "KeyX"),
    (8, "KeyC"),
    (9, "KeyV"),
    (11, "KeyB"),
    (12, "KeyQ"),
    (13, "KeyW"),
    (14, "KeyE"),
    (15, "KeyR"),
    (16, "KeyY"),
    (17, "KeyT"),
    (18, "Digit1"),
    (19, "Digit2"),
    (20, "Digit3"),
    (21, "Digit4"),
    (22, "Digit6"),
    (23, "Digit5"),
    (24, "Equal"),
    (25, "Digit9"),
    (26, "Digit7"),
    (27, "Minus"),
    (28, "Digit8"),
    (29, "Digit0"),
    (30, "BracketRight"),
    (31, "KeyO"),
    (32, "KeyU"),
    (33, "BracketLeft"),
    (34, "KeyI"),
    (35, "KeyP"),
    (36, "Enter"),
    (37, "KeyL"),
    (38, "KeyJ"),
    (39, "Quote"),
    (40, "KeyK"),
    (41, "Semicolon"),
    (42, "Backslash"),
    (43, "Comma"),
    (44, "Slash"),
    (45, "KeyN"),
    (46, "KeyM"),
    (47, "Period"),
    (48, "Tab"),
    (49, "Space"),
    (50, "Backquote"),
    (51, "Backspace"),
    (53, "Escape"),
    (64, "F17"),
    (65, "NumpadDecimal"),
    (67, "NumpadMultiply"),
    (69, "NumpadAdd"),
    (72, "AudioVolumeUp"),
    (73, "AudioVolumeDown"),
    (74, "AudioVolumeMute"),
    (75, "NumpadDivide"),
    (76, "NumpadEnter"),
    (78, "NumpadSubtract"),
    (79, "F18"),
    (80, "F19"),
    (81, "NumpadEqual"),
    (82, "Numpad0"),
    (83, "Numpad1"),
    (84, "Numpad2"),
    (85, "Numpad3"),
    (86, "Numpad4"),
    (87, "Numpad5"),
    (88, "Numpad6"),
    (89, "Numpad7"),
    (90, "F20"),
    (91, "Numpad8"),
    (92, "Numpad9"),
    (96, "F5"),
    (97, "F6"),
    (98, "F7"),
    (99, "F3"),
    (100, "F8"),
    (101, "F9"),
    (103, "F11"),
    (105, "F13"),
    (106, "F16"),
    (107, "F14"),
    (109, "F10"),
    (111, "F12"),
    (113, "F15"),
    (114, "Insert"),
    (115, "Home"),
    (116, "PageUp"),
    (117, "Delete"),
    (118, "F4"),
    (119, "End"),
    (120, "F2"),
    (121, "PageDown"),
    (122, "F1"),
    (123, "ArrowLeft"),
    (124, "ArrowRight"),
    (125, "ArrowDown"),
    (126, "ArrowUp"),
];

/// The modifier keys at the moment of the press, passed by the recorder
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ModifierKeys {
    pub meta: bool,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl ModifierKeys {
    fn carbon(self) -> u32 {
        [
            (self.meta, CARBON_COMMAND),
            (self.shift, CARBON_SHIFT),
            (self.alt, CARBON_OPTION),
            (self.ctrl, CARBON_CONTROL),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, bit)| bit)
        .sum()
    }

    fn is_empty(self) -> bool {
        self.carbon() == 0
    }

    /// Shift alone cannot be told apart from normal typing, so it is not a shortcut modifier
    fn has_command_option_or_control(self) -> bool {
        self.meta || self.alt || self.ctrl
    }
}

/// The result of recording a key
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// The shortcut to register
    Shortcut(Shortcut),
    /// Esc with no modifier keys. Stops recording (the current setting does not change)
    Cancel,
    /// Delete with no modifier keys. Clears the shortcut (recording continues)
    Clear,
    /// Cannot be registered (no modifier key, or a key not in the table). Recording continues
    Rejected,
}

/// Turns a pressed key into a recording result (the same rules as the KeyboardShortcuts recorder).
/// Esc with no modifier keys cancels, and Delete or Backspace clears. Any other key needs one of command, option or control.
/// Only function keys can be registered with no modifier keys. A shift-only combination cannot be registered, including Esc, Delete and Tab
/// (the same as the check in `keyDown` of KeyboardShortcuts' `RecorderCocoa.swift`.
/// The check for conflicts with system and app menus and the macOS 15.0/15.1 sandbox restriction are AppKit-specific, so they are out of scope)
pub fn record(code: &str, modifiers: ModifierKeys) -> Recorded {
    if modifiers.is_empty() {
        match code {
            "Escape" => return Recorded::Cancel,
            "Backspace" | "Delete" => return Recorded::Clear,
            _ => {}
        }
    }
    let Some(carbon_key_code) = carbon_key_code(code) else {
        return Recorded::Rejected;
    };
    if !(modifiers.has_command_option_or_control() || is_function_key(code)) {
        return Recorded::Rejected;
    }
    Recorded::Shortcut(Shortcut {
        carbon_key_code,
        carbon_modifiers: modifiers.carbon(),
    })
}

fn is_function_key(code: &str) -> bool {
    code.strip_prefix('F')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=20).contains(&number))
}

fn carbon_key_code(code: &str) -> Option<u32> {
    KEYS.iter()
        .find(|(_, candidate)| *candidate == code)
        .map(|(carbon, _)| *carbon)
}

/// The `KeyboardEvent.code` for a Carbon key code. A key code not in the table gives `None` (it cannot be registered)
pub fn code_for_carbon(carbon_key_code: u32) -> Option<&'static str> {
    KEYS.iter()
        .find(|(carbon, _)| *carbon == carbon_key_code)
        .map(|(_, code)| *code)
}

/// The key caps shown on screen. One modifier symbol at a time (in the order ⌃⌥⇧⌘), then the key's notation last. Example: `["⌥", "⌘", "P"]`
pub fn keys(shortcut: Shortcut) -> Vec<String> {
    let mut keys: Vec<String> = MODIFIER_GLYPHS
        .iter()
        .filter(|(bit, _)| shortcut.carbon_modifiers & bit != 0)
        .map(|(_, glyph)| (*glyph).to_owned())
        .collect();
    keys.push(match code_for_carbon(shortcut.carbon_key_code) {
        Some(code) => key_label(code),
        // Even for a key not in the table, such as an imported value, it still shows that a shortcut is set
        None => format!("Key {}", shortcut.carbon_key_code),
    });
    keys
}

fn key_label(code: &str) -> String {
    let fixed = match code {
        "Equal" => "=",
        "Minus" => "-",
        "BracketRight" => "]",
        "BracketLeft" => "[",
        "Quote" => "'",
        "Semicolon" => ";",
        "Backslash" => "\\",
        "Comma" => ",",
        "Slash" => "/",
        "Period" => ".",
        "Backquote" => "`",
        "Enter" => "↩",
        "NumpadEnter" => "⌤",
        "Tab" => "⇥",
        "Backspace" => "⌫",
        "Delete" => "⌦",
        "Escape" => "⎋",
        "Home" => "↖",
        "End" => "↘",
        "PageUp" => "⇞",
        "PageDown" => "⇟",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "NumpadDecimal" => "Numpad .",
        "NumpadMultiply" => "Numpad *",
        "NumpadAdd" => "Numpad +",
        "NumpadDivide" => "Numpad /",
        "NumpadSubtract" => "Numpad -",
        "NumpadEqual" => "Numpad =",
        "AudioVolumeUp" => "Volume Up",
        "AudioVolumeDown" => "Volume Down",
        "AudioVolumeMute" => "Mute",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_owned();
    }
    if let Some(letter) = code.strip_prefix("Key") {
        return letter.to_owned();
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return digit.to_owned();
    }
    if let Some(digit) = code.strip_prefix("Numpad") {
        return format!("Numpad {digit}");
    }
    // F1 to F20 and Space (the code is the notation as it is)
    code.to_owned()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const COMMAND: ModifierKeys = ModifierKeys {
        meta: true,
        shift: false,
        alt: false,
        ctrl: false,
    };
    const NONE: ModifierKeys = ModifierKeys {
        meta: false,
        shift: false,
        alt: false,
        ctrl: false,
    };

    fn shortcut(key: u32, modifiers: u32) -> Shortcut {
        Shortcut {
            carbon_key_code: key,
            carbon_modifiers: modifiers,
        }
    }

    #[test]
    fn the_table_has_no_duplicates() {
        let carbon_codes: HashSet<_> = KEYS.iter().map(|(carbon, _)| *carbon).collect();
        let codes: HashSet<_> = KEYS.iter().map(|(_, code)| *code).collect();

        assert_eq!(carbon_codes.len(), KEYS.len());
        assert_eq!(codes.len(), KEYS.len());
    }

    #[test]
    fn well_known_keys_map_to_the_carbon_codes() {
        // kVK_ANSI_P=35、kVK_ANSI_1=18、kVK_F1=122、kVK_Space=49、kVK_ForwardDelete=117、kVK_UpArrow=126
        for (code, carbon) in [
            ("KeyP", 35),
            ("KeyA", 0),
            ("KeyZ", 6),
            ("Digit1", 18),
            ("F1", 122),
            ("Space", 49),
            ("Delete", 117),
            ("ArrowUp", 126),
            ("Enter", 36),
            ("Backspace", 51),
            ("Numpad0", 82),
        ] {
            assert_eq!(carbon_key_code(code), Some(carbon), "{code}");
            assert_eq!(code_for_carbon(carbon), Some(code));
        }
    }

    #[test]
    fn a_key_with_command_option_or_control_is_recorded_as_carbon() {
        // cmdKey=256, shiftKey=512, optionKey=2048, controlKey=4096
        let all = ModifierKeys {
            meta: true,
            shift: true,
            alt: true,
            ctrl: true,
        };
        assert_eq!(
            record("KeyP", COMMAND),
            Recorded::Shortcut(shortcut(35, 256))
        );
        assert_eq!(
            record("KeyP", all),
            Recorded::Shortcut(shortcut(35, 256 + 512 + 2048 + 4096))
        );
        let option_command = ModifierKeys {
            alt: true,
            ..COMMAND
        };
        // An imported Swift app example (2304 = cmd + option)
        assert_eq!(
            record("KeyP", option_command),
            Recorded::Shortcut(shortcut(35, 2304))
        );
    }

    #[test]
    fn each_of_command_option_and_control_alone_is_enough() {
        let only = |meta, alt, ctrl| ModifierKeys {
            meta,
            alt,
            ctrl,
            shift: false,
        };
        assert_eq!(
            record("KeyP", only(true, false, false)),
            Recorded::Shortcut(shortcut(35, CARBON_COMMAND))
        );
        assert_eq!(
            record("KeyP", only(false, true, false)),
            Recorded::Shortcut(shortcut(35, CARBON_OPTION))
        );
        assert_eq!(
            record("KeyP", only(false, false, true)),
            Recorded::Shortcut(shortcut(35, CARBON_CONTROL))
        );
    }

    #[test]
    fn a_modifier_is_required_except_for_function_keys() {
        let shift = ModifierKeys {
            shift: true,
            ..NONE
        };
        assert_eq!(record("KeyP", NONE), Recorded::Rejected);
        assert_eq!(record("KeyP", shift), Recorded::Rejected);
        assert_eq!(record("ArrowUp", NONE), Recorded::Rejected);
        assert_eq!(record("F5", NONE), Recorded::Shortcut(shortcut(96, 0)));
        assert_eq!(record("F20", NONE), Recorded::Shortcut(shortcut(90, 0)));
        // A code that merely starts with "F" is not a function key
        assert!(!is_function_key("F21"));
        assert!(!is_function_key("F0"));
        assert!(!is_function_key("Fn"));
    }

    #[test]
    fn escape_cancels_and_delete_clears_only_without_modifiers() {
        assert_eq!(record("Escape", NONE), Recorded::Cancel);
        assert_eq!(record("Backspace", NONE), Recorded::Clear);
        assert_eq!(record("Delete", NONE), Recorded::Clear);
        // With a modifier key, it can be registered as an ordinary key
        assert_eq!(
            record("Escape", COMMAND),
            Recorded::Shortcut(shortcut(53, 256))
        );
        assert_eq!(
            record("Backspace", COMMAND),
            Recorded::Shortcut(shortcut(51, 256))
        );
    }

    #[test]
    fn shift_alone_does_not_make_escape_delete_or_tab_special_or_valid() {
        let shift = ModifierKeys {
            shift: true,
            ..NONE
        };
        assert_eq!(record("Escape", shift), Recorded::Rejected);
        assert_eq!(record("Backspace", shift), Recorded::Rejected);
        assert_eq!(record("Delete", shift), Recorded::Rejected);
        assert_eq!(record("Tab", shift), Recorded::Rejected);
        // A function key can be registered with shift alone
        assert_eq!(record("F5", shift), Recorded::Shortcut(shortcut(96, 512)));
    }

    #[test]
    fn keys_the_table_lacks_are_rejected() {
        assert_eq!(record("IntlBackslash", COMMAND), Recorded::Rejected);
        assert_eq!(record("ShiftLeft", COMMAND), Recorded::Rejected);
        assert_eq!(record("CapsLock", COMMAND), Recorded::Rejected);
        assert_eq!(record("", COMMAND), Recorded::Rejected);
        assert_eq!(code_for_carbon(200), None);
        assert_eq!(code_for_carbon(55), None);
    }

    #[test]
    fn every_symbol_and_special_key_has_its_own_label() {
        for (code, expected) in [
            ("Equal", "="),
            ("Minus", "-"),
            ("BracketRight", "]"),
            ("BracketLeft", "["),
            ("Quote", "'"),
            ("Semicolon", ";"),
            ("Backslash", "\\"),
            ("Comma", ","),
            ("Slash", "/"),
            ("Period", "."),
            ("Backquote", "`"),
            ("Enter", "↩"),
            ("NumpadEnter", "⌤"),
            ("Tab", "⇥"),
            ("Space", "Space"),
            ("Backspace", "⌫"),
            ("Delete", "⌦"),
            ("Escape", "⎋"),
            ("Home", "↖"),
            ("End", "↘"),
            ("PageUp", "⇞"),
            ("PageDown", "⇟"),
            ("ArrowLeft", "←"),
            ("ArrowRight", "→"),
            ("ArrowUp", "↑"),
            ("ArrowDown", "↓"),
            ("NumpadDecimal", "Numpad ."),
            ("NumpadMultiply", "Numpad *"),
            ("NumpadAdd", "Numpad +"),
            ("NumpadDivide", "Numpad /"),
            ("NumpadSubtract", "Numpad -"),
            ("NumpadEqual", "Numpad ="),
            ("AudioVolumeUp", "Volume Up"),
            ("AudioVolumeDown", "Volume Down"),
            ("AudioVolumeMute", "Mute"),
            ("KeyP", "P"),
            ("Digit7", "7"),
            ("Numpad3", "Numpad 3"),
            ("F12", "F12"),
        ] {
            assert_eq!(key_label(code), expected, "{code}");
        }
    }

    fn keycaps(key: u32, modifiers: u32) -> Vec<String> {
        keys(shortcut(key, modifiers))
    }

    #[test]
    fn each_modifier_and_the_key_are_separate_keycaps() {
        assert_eq!(keycaps(111, 256), ["⌘", "F12"]);
        assert_eq!(keycaps(49, 2048), ["⌥", "Space"]);
        assert_eq!(keycaps(35, 2304), ["⌥", "⌘", "P"]);
        assert_eq!(keycaps(122, 0), ["F1"]);
        assert_eq!(keycaps(82, 256), ["⌘", "Numpad 0"]);
    }

    #[test]
    fn the_keycaps_list_modifiers_in_the_system_order() {
        assert_eq!(
            keycaps(
                35,
                CARBON_COMMAND | CARBON_SHIFT | CARBON_OPTION | CARBON_CONTROL
            ),
            ["⌃", "⌥", "⇧", "⌘", "P"]
        );
        assert_eq!(keycaps(117, CARBON_CONTROL), ["⌃", "⌦"]);
    }

    #[test]
    fn a_key_code_outside_the_table_still_shows_as_a_keycap() {
        assert_eq!(keycaps(200, 256), ["⌘", "Key 200"]);
    }
}

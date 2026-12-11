//! Registers the global shortcut (`Effect::RegisterShortcut`).
//! The core keeps it in the storage format of the KeyboardShortcuts library (a Carbon key code and modifiers).
//! The key table in the core's `shortcut_keys` is the single source of truth, and this code only maps to the plugin's `Code` / `Modifiers`.

use patrol_core::shell_settings::Shortcut;
use patrol_core::shortcut_keys::{
    code_for_carbon, CARBON_COMMAND, CARBON_CONTROL, CARBON_OPTION, CARBON_SHIFT,
};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers};

/// The mapping between the Carbon modifier bits and the plugin's `Modifiers`
const MODIFIERS: [(u32, Modifiers); 4] = [
    (CARBON_COMMAND, Modifiers::SUPER),
    (CARBON_SHIFT, Modifiers::SHIFT),
    (CARBON_OPTION, Modifiers::ALT),
    (CARBON_CONTROL, Modifiers::CONTROL),
];

/// A shortcut that cannot be registered. It happens when the saved value is broken or when it uses a key this app does not handle
#[derive(Debug, PartialEq, Eq)]
pub enum Unsupported {
    KeyCode(u32),
    Modifiers(u32),
}

/// Turns a Carbon-format shortcut into the `(modifiers, key)` that the plugin registers
pub fn convert(shortcut: Shortcut) -> Result<(Modifiers, Code), Unsupported> {
    let code = code_for_carbon(shortcut.carbon_key_code)
        .and_then(|code| code.parse::<Code>().ok())
        .ok_or(Unsupported::KeyCode(shortcut.carbon_key_code))?;
    let mut modifiers = Modifiers::empty();
    let mut known = 0;
    for (bit, modifier) in MODIFIERS {
        known |= bit;
        if shortcut.carbon_modifiers & bit != 0 {
            modifiers |= modifier;
        }
    }
    // Silently dropping an unknown bit would register a different combination
    if shortcut.carbon_modifiers & !known != 0 {
        return Err(Unsupported::Modifiers(shortcut.carbon_modifiers));
    }
    Ok((modifiers, code))
}

/// Removes the registered shortcut and then registers the new one. `None` only removes it.
/// Even if registration fails (another app is using it, for example), the core's saved value stays as it is, and only a log is written
pub fn register(app: &AppHandle, shortcut: Option<Shortcut>) {
    let shortcuts = app.global_shortcut();
    if let Err(e) = shortcuts.unregister_all() {
        eprintln!("[patrol] ショートカットを解除できない: {e}");
    }
    let Some(shortcut) = shortcut else {
        eprintln!("[patrol] ショートカットを解除した");
        return;
    };
    let (modifiers, code) = match convert(shortcut) {
        Ok(converted) => converted,
        Err(e) => {
            eprintln!("[patrol] ショートカット {shortcut:?} は登録できない: {e:?}");
            return;
        }
    };
    let hotkey = tauri_plugin_global_shortcut::Shortcut::new(
        (!modifiers.is_empty()).then_some(modifiers),
        code,
    );
    match shortcuts.register(hotkey) {
        Ok(()) => eprintln!("[patrol] ショートカットを登録した: {hotkey}"),
        Err(e) => eprintln!("[patrol] ショートカット {hotkey} を登録できない: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carbon(key: u32, modifiers: u32) -> Shortcut {
        Shortcut {
            carbon_key_code: key,
            carbon_modifiers: modifiers,
        }
    }

    #[test]
    fn every_key_in_the_core_table_is_a_plugin_code() {
        let codes: Vec<_> = (0..=u8::MAX)
            .filter_map(|carbon| code_for_carbon(u32::from(carbon)))
            .collect();

        assert_eq!(codes.len(), 102);
        for code in codes {
            assert!(code.parse::<Code>().is_ok(), "{code}");
        }
    }

    #[test]
    fn letters_digits_and_function_keys_convert() {
        // kVK_ANSI_P=35、kVK_ANSI_1=18、kVK_F1=122、kVK_Space=49、kVK_ForwardDelete=117
        for (key, code) in [
            (35, Code::KeyP),
            (18, Code::Digit1),
            (122, Code::F1),
            (49, Code::Space),
            (117, Code::Delete),
            (126, Code::ArrowUp),
            (36, Code::Enter),
            (51, Code::Backspace),
            (82, Code::Numpad0),
        ] {
            assert_eq!(convert(carbon(key, 0)), Ok((Modifiers::empty(), code)));
        }
    }

    #[test]
    fn every_ansi_letter_is_covered() {
        // kVK_ANSI_A..Z. They line up by physical key position, independent of the layout
        let letters = [
            (0, Code::KeyA),
            (11, Code::KeyB),
            (8, Code::KeyC),
            (2, Code::KeyD),
            (14, Code::KeyE),
            (3, Code::KeyF),
            (5, Code::KeyG),
            (4, Code::KeyH),
            (34, Code::KeyI),
            (38, Code::KeyJ),
            (40, Code::KeyK),
            (37, Code::KeyL),
            (46, Code::KeyM),
            (45, Code::KeyN),
            (31, Code::KeyO),
            (35, Code::KeyP),
            (12, Code::KeyQ),
            (15, Code::KeyR),
            (1, Code::KeyS),
            (17, Code::KeyT),
            (32, Code::KeyU),
            (9, Code::KeyV),
            (13, Code::KeyW),
            (7, Code::KeyX),
            (16, Code::KeyY),
            (6, Code::KeyZ),
        ];
        for (key, code) in letters {
            assert_eq!(convert(carbon(key, 0)), Ok((Modifiers::empty(), code)));
        }
    }

    #[test]
    fn carbon_modifier_bits_map_to_the_plugin_modifiers() {
        // cmdKey=256, shiftKey=512, optionKey=2048, controlKey=4096
        assert_eq!(convert(carbon(35, 256)).unwrap().0, Modifiers::SUPER);
        assert_eq!(convert(carbon(35, 512)).unwrap().0, Modifiers::SHIFT);
        assert_eq!(convert(carbon(35, 2048)).unwrap().0, Modifiers::ALT);
        assert_eq!(convert(carbon(35, 4096)).unwrap().0, Modifiers::CONTROL);
        // An example imported from the Swift app (2304 = cmd + option)
        assert_eq!(
            convert(carbon(35, 2304)).unwrap().0,
            Modifiers::SUPER | Modifiers::ALT
        );
        assert_eq!(
            convert(carbon(35, 256 + 512 + 2048 + 4096)).unwrap().0,
            Modifiers::SUPER | Modifiers::SHIFT | Modifiers::ALT | Modifiers::CONTROL
        );
    }

    #[test]
    fn unknown_keys_and_modifier_bits_are_rejected() {
        assert_eq!(convert(carbon(200, 256)), Err(Unsupported::KeyCode(200)));
        // A modifier key itself (kVK_Command=55) is not a key
        assert_eq!(convert(carbon(55, 0)), Err(Unsupported::KeyCode(55)));
        // A value with a bit that is not in the table, such as capsLock (1024), would be a different combination, so it is not registered
        assert_eq!(
            convert(carbon(35, 256 | 1024)),
            Err(Unsupported::Modifiers(256 | 1024))
        );
    }
}

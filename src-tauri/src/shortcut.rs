//! グローバルショートカットの登録(`Effect::RegisterShortcut`)。
//! コアはKeyboardShortcutsライブラリの保存形式(Carbonのキーコードと修飾キー)で持つため、
//! プラグインの `Code` / `Modifiers` への変換表をここ1か所に置く。

use patrol_core::shell_settings::Shortcut;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers};

/// Carbonの修飾キーのビット(`cmdKey` など)と、プラグインの `Modifiers` の対応
const MODIFIERS: [(u32, Modifiers); 4] = [
    (1 << 8, Modifiers::SUPER),
    (1 << 9, Modifiers::SHIFT),
    (1 << 11, Modifiers::ALT),
    (1 << 12, Modifiers::CONTROL),
];

/// Carbonの仮想キーコード(`kVK_*`)と `Code` の対応。
/// プラグイン(global-hotkey)がmacOSで登録できるキーのうち、修飾キーとロック系を除いた全部。
/// 表にないキーコードは登録しない
const KEYS: [(u32, Code); 102] = [
    (0, Code::KeyA),
    (1, Code::KeyS),
    (2, Code::KeyD),
    (3, Code::KeyF),
    (4, Code::KeyH),
    (5, Code::KeyG),
    (6, Code::KeyZ),
    (7, Code::KeyX),
    (8, Code::KeyC),
    (9, Code::KeyV),
    (11, Code::KeyB),
    (12, Code::KeyQ),
    (13, Code::KeyW),
    (14, Code::KeyE),
    (15, Code::KeyR),
    (16, Code::KeyY),
    (17, Code::KeyT),
    (18, Code::Digit1),
    (19, Code::Digit2),
    (20, Code::Digit3),
    (21, Code::Digit4),
    (22, Code::Digit6),
    (23, Code::Digit5),
    (24, Code::Equal),
    (25, Code::Digit9),
    (26, Code::Digit7),
    (27, Code::Minus),
    (28, Code::Digit8),
    (29, Code::Digit0),
    (30, Code::BracketRight),
    (31, Code::KeyO),
    (32, Code::KeyU),
    (33, Code::BracketLeft),
    (34, Code::KeyI),
    (35, Code::KeyP),
    (36, Code::Enter),
    (37, Code::KeyL),
    (38, Code::KeyJ),
    (39, Code::Quote),
    (40, Code::KeyK),
    (41, Code::Semicolon),
    (42, Code::Backslash),
    (43, Code::Comma),
    (44, Code::Slash),
    (45, Code::KeyN),
    (46, Code::KeyM),
    (47, Code::Period),
    (48, Code::Tab),
    (49, Code::Space),
    (50, Code::Backquote),
    (51, Code::Backspace),
    (53, Code::Escape),
    (64, Code::F17),
    (65, Code::NumpadDecimal),
    (67, Code::NumpadMultiply),
    (69, Code::NumpadAdd),
    (72, Code::AudioVolumeUp),
    (73, Code::AudioVolumeDown),
    (74, Code::AudioVolumeMute),
    (75, Code::NumpadDivide),
    (76, Code::NumpadEnter),
    (78, Code::NumpadSubtract),
    (79, Code::F18),
    (80, Code::F19),
    (81, Code::NumpadEqual),
    (82, Code::Numpad0),
    (83, Code::Numpad1),
    (84, Code::Numpad2),
    (85, Code::Numpad3),
    (86, Code::Numpad4),
    (87, Code::Numpad5),
    (88, Code::Numpad6),
    (89, Code::Numpad7),
    (90, Code::F20),
    (91, Code::Numpad8),
    (92, Code::Numpad9),
    (96, Code::F5),
    (97, Code::F6),
    (98, Code::F7),
    (99, Code::F3),
    (100, Code::F8),
    (101, Code::F9),
    (103, Code::F11),
    (105, Code::F13),
    (106, Code::F16),
    (107, Code::F14),
    (109, Code::F10),
    (111, Code::F12),
    (113, Code::F15),
    (114, Code::Insert),
    (115, Code::Home),
    (116, Code::PageUp),
    (117, Code::Delete),
    (118, Code::F4),
    (119, Code::End),
    (120, Code::F2),
    (121, Code::PageDown),
    (122, Code::F1),
    (123, Code::ArrowLeft),
    (124, Code::ArrowRight),
    (125, Code::ArrowDown),
    (126, Code::ArrowUp),
];

/// 登録できないショートカット。保存済みの値が壊れているか、このアプリが扱わないキーのときに出る
#[derive(Debug, PartialEq, Eq)]
pub enum Unsupported {
    KeyCode(u32),
    Modifiers(u32),
}

/// Carbonの形式のショートカットを、プラグインが登録する `(修飾キー, キー)` にする
pub fn convert(shortcut: Shortcut) -> Result<(Modifiers, Code), Unsupported> {
    let code = KEYS
        .iter()
        .find(|(carbon, _)| *carbon == shortcut.carbon_key_code)
        .map(|(_, code)| *code)
        .ok_or(Unsupported::KeyCode(shortcut.carbon_key_code))?;
    let mut modifiers = Modifiers::empty();
    let mut known = 0;
    for (bit, modifier) in MODIFIERS {
        known |= bit;
        if shortcut.carbon_modifiers & bit != 0 {
            modifiers |= modifier;
        }
    }
    // 未知のビットを黙って捨てると、別の組み合わせを登録してしまう
    if shortcut.carbon_modifiers & !known != 0 {
        return Err(Unsupported::Modifiers(shortcut.carbon_modifiers));
    }
    Ok((modifiers, code))
}

/// 登録済みのショートカットを外してから、新しいものを登録する。`None` は解除だけ。
/// 登録できなくても(他のアプリが使用中など)、コアの保存値はそのままにして、ログだけ残す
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
    use std::collections::HashSet;

    use super::*;

    fn carbon(key: u32, modifiers: u32) -> Shortcut {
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
        // kVK_ANSI_A..Z。レイアウトに依らない物理キーの位置で並ぶ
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
        // 取り込んだSwift版の例(2304 = cmd + option)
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
        // 修飾キー自身(kVK_Command=55)はキーにならない
        assert_eq!(convert(carbon(55, 0)), Err(Unsupported::KeyCode(55)));
        // capsLock(1024)など、表にないビットが混じる値は、別の組み合わせになるため登録しない
        assert_eq!(
            convert(carbon(35, 256 | 1024)),
            Err(Unsupported::Modifiers(256 | 1024))
        );
    }
}

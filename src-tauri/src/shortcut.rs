//! グローバルショートカットの登録(`Effect::RegisterShortcut`)。
//! コアはKeyboardShortcutsライブラリの保存形式(Carbonのキーコードと修飾キー)で持つ。
//! キーの表はコアの `shortcut_keys` が唯一の正で、ここはプラグインの `Code` / `Modifiers` に当てはめるだけ。

use patrol_core::shell_settings::Shortcut;
use patrol_core::shortcut_keys::{
    code_for_carbon, CARBON_COMMAND, CARBON_CONTROL, CARBON_OPTION, CARBON_SHIFT,
};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers};

/// Carbonの修飾キーのビットと、プラグインの `Modifiers` の対応
const MODIFIERS: [(u32, Modifiers); 4] = [
    (CARBON_COMMAND, Modifiers::SUPER),
    (CARBON_SHIFT, Modifiers::SHIFT),
    (CARBON_OPTION, Modifiers::ALT),
    (CARBON_CONTROL, Modifiers::CONTROL),
];

/// 登録できないショートカット。保存済みの値が壊れているか、このアプリが扱わないキーのときに出る
#[derive(Debug, PartialEq, Eq)]
pub enum Unsupported {
    KeyCode(u32),
    Modifiers(u32),
}

/// Carbonの形式のショートカットを、プラグインが登録する `(修飾キー, キー)` にする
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

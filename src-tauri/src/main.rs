//! Patrol の Tauri シェル。OS との接続(トレイ、パネル、ショートカット)と、コアとUIの橋渡しだけを担う。
//! 判断はすべて `patrol-core` にあり、ここでは `Action` を渡して `ViewState` を流す。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(debug_assertions)]
mod debug;
mod ipc;
mod panel;
mod tray;

use std::sync::{Arc, Mutex};

use patrol_core::ids::SequentialIdGenerator;
use patrol_core::kv_store::MemoryStore;
use patrol_core::Core;
use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// パネルのウィンドウのラベル(tauri.conf.json と対応する)
pub const PANEL: &str = "panel";
const SHORTCUT: &str = "CommandOrControl+Alt+P";

/// コアは Mutex の中に置き、IPC のコマンドとデバッグ用の処理から同じものを触る。
pub struct CoreState(pub Mutex<Core>);

fn main() {
    let builder = tauri::Builder::default().plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    panel::toggle(app, "shortcut");
                }
            })
            .build(),
    );
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .invoke_handler(tauri::generate_handler![ipc::view_state, ipc::dispatch])
        .setup(|app| {
            // Dock にアイコンを出さない(メニューバー常駐)
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // 暫定: OSのアダプタが結線されるまでの仮の構成(メモリ上の保存先、固定の時計、連番のID)
            let core = Core::new(
                Arc::new(MemoryStore::new()),
                Box::new(Default::default),
                Box::new(SequentialIdGenerator::new()),
            );
            app.manage(CoreState(Mutex::new(core)));
            app.manage(panel::PanelState::default());

            tray::build(app)?;
            #[cfg(target_os = "macos")]
            panel::convert_to_nspanel(app.handle())?;

            if let Err(e) = app.global_shortcut().register(SHORTCUT) {
                eprintln!("[patrol] ショートカット {SHORTCUT} を登録できない: {e}");
            }

            #[cfg(debug_assertions)]
            debug::run_launch_hooks(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != PANEL {
                return;
            }
            match event {
                WindowEvent::Focused(false) => panel::on_blur(window.app_handle()),
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    panel::hide(window.app_handle(), "close requested");
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

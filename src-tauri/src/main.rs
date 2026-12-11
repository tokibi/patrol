//! Patrol の Tauri シェル。OS との接続(トレイ、パネル、ショートカット)と、コアとUIの橋渡しだけを担う。
//! 判断はすべて `patrol-core` にあり、ここでは `Action` を渡して `ViewState` を流す。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod appkit_symbol;
mod command_runner;
mod copy;
#[cfg(debug_assertions)]
mod debug;
mod file_store;
mod http_transport;
mod ipc;
mod login_item;
mod login_path;
mod menu_bar_label;
mod notification;
mod panel;
mod polling_loop;
mod random_ids;
mod revision;
mod settings_dialog;
mod shortcut;
#[cfg(target_os = "macos")]
mod swift_preferences;
mod symbol_scheme;
mod system_locale;
mod tooltip;
mod tray;

use std::sync::{Arc, Mutex};

use patrol_core::polling::Clock;
use patrol_core::{polling_service, Core};
use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

/// パネルのウィンドウのラベル(tauri.conf.json と対応する)
pub const PANEL: &str = "panel";

/// コアは Mutex の中に置き、IPC のコマンド、メニューバー、ポーリングのループから同じものを触る。
pub struct CoreState(pub Mutex<Core>);

/// 実行時の時計。コアとポーリングは現在時刻を直接取得せず、これを受け取る
fn system_clock() -> Clock {
    Box::new(chrono::Utc::now)
}

/// 端末のタイムゾーンでのUTCオフセット。アクティビティの「今日・昨日」の日付の境界に使う
fn local_offset() -> patrol_core::LocalOffset {
    use chrono::{Offset, TimeZone};
    Box::new(|at| {
        chrono::Local
            .offset_from_utc_datetime(&at.naive_utc())
            .fix()
    })
}

fn main() {
    tooltip::shorten_initial_delay();
    // WebViewのアイコンはSFシンボルを描いて返す(画像は同梱しない)
    let symbols = symbol_scheme::SymbolCache::default();
    let builder = tauri::Builder::default()
        .register_uri_scheme_protocol(symbol_scheme::SCHEME, move |_context, request| {
            symbol_scheme::respond(&symbols, &request)
        })
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        eprintln!("[patrol] ショートカットが押された: {shortcut}");
                        panel::toggle(app, "shortcut");
                    }
                })
                .build(),
        );
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .invoke_handler(tauri::generate_handler![
            ipc::view_state,
            ipc::dispatch,
            ipc::open_url
        ])
        .setup(|app| {
            // Dock にアイコンを出さない(メニューバー常駐)
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let store = Arc::new(file_store::FileStore::for_app(app.handle())?);
            // Swift版のデータは、コアがストアを読む前の初回起動で一度だけ取り込む
            #[cfg(target_os = "macos")]
            swift_preferences::import_swift_data(store.as_ref());
            let core = Core::new(
                store,
                system_clock(),
                Box::new(random_ids::RandomIdGenerator),
                system_locale::current(),
                copy::initial_names,
            )
            .with_local_offset(local_offset());
            let startup_effects = core.startup_effects();
            app.manage(CoreState(Mutex::new(core)));
            app.manage(revision::Revisions::default());
            app.manage(panel::PanelState::default());
            app.manage(polling_loop::Refresher::default());

            let presenter = notification::NotificationPresenter::start();
            app.manage(presenter.clone());

            // tray::build がコアの状態を読むため、CoreState を管理した後に呼ぶ
            tray::build(app, tray::StatusItemCallbacks::for_core(app.handle()))?;
            #[cfg(target_os = "macos")]
            panel::convert_to_nspanel(app.handle())?;
            // 最初の表示から保存済みのペイン幅で開くため、公開より前にウィンドウの幅を合わせる
            let initial = app
                .state::<revision::Revisions>()
                .snapshot(&app.state::<CoreState>().0);
            panel::fit_to_width(
                app.handle(),
                initial.revision,
                initial.view.layout.panel_width,
            );

            // 保存済みの値ではなく、OSのログイン項目の実際の状態を設定に出す
            ipc::sync_launch_at_login(app.handle());
            // 起動時の処理(保存済みショートカットの登録)。ショートカットはコアが値を持つときだけ登録する
            ipc::run_effects(app.handle(), startup_effects);

            // ログインシェルのPATHを裏で解決する。`gh` を起動するランナーが完了を待つので、最初のtickも正しいPATHで動く
            let login_path = Arc::new(login_path::LoginPath::from_env());
            app.manage(login_path.clone());
            let resolving = login_path.clone();
            tauri::async_runtime::spawn(async move {
                resolving.get().await;
            });
            let transport =
                http_transport::ReqwestTransport::new(&app.package_info().version.to_string())
                    .map_err(|error| format!("HTTPクライアントを作れない: {error:?}"))?;
            let service = polling_service(
                Arc::new(transport),
                Arc::new(command_runner::ProcessCommandRunner::new(login_path)),
                system_clock(),
            );
            tauri::async_runtime::spawn(polling_loop::run(
                app.handle().clone(),
                service,
                presenter,
            ));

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

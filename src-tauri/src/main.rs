//! The Tauri shell of Patrol. It only connects to the OS (tray, panel, shortcut) and bridges the core and the UI.
//! All decisions live in `patrol-core`. This code passes `Action` in and emits `ViewState`.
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

/// The label of the panel window (it matches tauri.conf.json)
pub const PANEL: &str = "panel";

/// The core sits inside a Mutex, and the IPC commands, the menu bar and the polling loop all touch the same one.
pub struct CoreState(pub Mutex<Core>);

/// The runtime clock. The core and the polling do not read the current time directly, so they receive this
fn system_clock() -> Clock {
    Box::new(chrono::Utc::now)
}

/// The UTC offset of the device's time zone. It decides the date boundary for "today" and "yesterday" in the activity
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
    // The WebView icon is a rendered SF Symbol that the app returns (no image is bundled)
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
            // No Dock icon (the app lives in the menu bar)
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let store = Arc::new(file_store::FileStore::for_app(app.handle())?);
            // The Swift app's data is imported once, on the first launch, before the core reads the store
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

            // `tray::build` reads the core's state, so this is called after `CoreState` is managed
            tray::build(app, tray::StatusItemCallbacks::for_core(app.handle()))?;
            #[cfg(target_os = "macos")]
            panel::convert_to_nspanel(app.handle())?;
            // So that the first display opens with the saved pane width, the window width is set before it is shown
            let initial = app
                .state::<revision::Revisions>()
                .snapshot(&app.state::<CoreState>().0);
            panel::fit_to_width(
                app.handle(),
                initial.revision,
                initial.view.layout.panel_width,
            );

            // The settings show the actual state of the OS login item, not the saved value
            ipc::sync_launch_at_login(app.handle());
            // Startup work (registering the saved shortcut). The shortcut is registered only when the core holds a value
            ipc::run_effects(app.handle(), startup_effects);

            // Resolves the login shell's PATH in the background. The runner that starts `gh` waits for it, so even the first tick runs with the right PATH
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

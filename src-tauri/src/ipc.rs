//! The bridge between the core and the UI. The UI reads the initial state with `view_state` and passes operations with `dispatch`.
//! After updating the core, `dispatch` emits the new `ViewState` as the `state` event.
use patrol_core::{Action, Effect, FrameView, ViewStateUpdate};
use tauri::{AppHandle, Emitter, EventTarget, Manager, State};

use crate::polling_loop::Refresher;
use crate::revision::Revisions;
use crate::{
    display, login_item, panel, settings_dialog, shortcut, tray, CoreState, PANEL, STANDARD,
};

/// The name of the event that the UI subscribes to
pub const STATE_EVENT: &str = "state";

/// The webview that shows the state of this frame. The other surface is hidden, so it does not need the event.
/// A webview that loads later reads the state with `view_state`
fn state_target(frame: &FrameView) -> &'static str {
    match frame {
        FrameView::Floating { .. } => PANEL,
        FrameView::Standard { .. } => STANDARD,
    }
}

/// Loads the initial state. It belongs to the same revision sequence as the `state` event, and the UI keeps the newer one
#[tauri::command]
pub fn view_state(core: State<'_, CoreState>, revisions: State<'_, Revisions>) -> ViewStateUpdate {
    let snapshot = revisions.snapshot(&core.0);
    ViewStateUpdate {
        revision: snapshot.revision,
        view: snapshot.view,
    }
}

/// Allows `open` for a URL. The UI and notifications open only GitHub PR, issue and check URLs, so anything other than http(s) is not opened
pub(crate) fn is_openable(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| matches!(parsed.scheme(), "http" | "https"))
}

/// Opens a link in the browser (a click on the title or repository of a PR, issue or check)
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !is_openable(&url) {
        return Err(format!("開けないURL: {url}"));
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn dispatch(app: AppHandle, action: Action) -> Result<(), String> {
    apply(&app, action)
}

/// Passes an operation to the core, runs the effects it returns, and sends the updated state to the UI and the menu bar.
/// The IPC commands, the menu bar clicks and the debug handler share it
pub fn apply(app: &AppHandle, action: Action) -> Result<(), String> {
    // When the settings open, it reflects the actual state of the OS login item in the display (the initialization of the Swift app's `SettingsView`)
    if matches!(action, Action::OpenSettings | Action::ToggleSettings) {
        sync_launch_at_login(app);
    }
    let effects = app.state::<CoreState>().0.lock().unwrap().dispatch(action);
    run_effects(app, effects);
    publish(app)
}

/// Runs the effects the core returned, in the shell.
/// `RefreshNow` wakes the polling loop so that the next tick fetches every host again.
/// The settings file dialog returns the chosen result to the core as another `Action`
pub fn run_effects(app: &AppHandle, effects: Vec<Effect>) {
    for effect in effects {
        match effect {
            Effect::RefreshNow => app.state::<Refresher>().request(),
            Effect::SetLaunchAtLogin(enabled) => set_launch_at_login(app, enabled),
            Effect::RegisterShortcut(shortcut) => shortcut::register(app, shortcut),
            Effect::ApplyWindowStyle(style) => display::apply(app, style),
            Effect::ExportSettings { text } => settings_dialog::export(app, text),
            Effect::ImportSettingsRequested => settings_dialog::import(app),
            Effect::ApplyLocale(locale) => tray::apply_locale(app, locale),
            Effect::HidePanel => hide_panel(app),
            Effect::Quit => app.exit(0),
        }
    }
}

/// Hides the floating panel. Effects can run off the main thread, and hiding a panel must happen on it
fn hide_panel(app: &AppHandle) {
    if let Err(e) = app.run_on_main_thread({
        let app = app.clone();
        move || panel::hide(&app, "escape")
    }) {
        eprintln!("[patrol] メインスレッドへ渡せない: {e}");
    }
}

/// Registers or unregisters the login item. On failure, it reports the actual state to the core and restores the display
fn set_launch_at_login(app: &AppHandle, enabled: bool) {
    match login_item::set(enabled) {
        Ok(()) => eprintln!("[patrol] ログイン項目を{}にした", on_off(enabled)),
        Err(e) => {
            eprintln!("[patrol] ログイン項目を{}にできない: {e}", on_off(enabled));
            sync_launch_at_login(app);
        }
    }
}

/// Reports the actual state of the OS login item to the core. If it differs from the core's value, the settings display follows the OS.
/// It is called at startup and when the settings open. Publishing the state is left to the caller's `publish`
pub fn sync_launch_at_login(app: &AppHandle) {
    let enabled = login_item::is_enabled();
    eprintln!("[patrol] ログイン項目の実際の状態: {}", on_off(enabled));
    let effects = app
        .state::<CoreState>()
        .0
        .lock()
        .unwrap()
        .dispatch(Action::SyncLaunchAtLogin { enabled });
    debug_assert!(effects.is_empty());
}

fn on_off(enabled: bool) -> &'static str {
    if enabled {
        "有効"
    } else {
        "無効"
    }
}

/// Sends the core's current state to the UI (the `state` event), the menu bar label and the window frame.
/// A selection change or a finished fetch changes both the panel's counts and the label, so the three are always updated together.
/// It is called concurrently from the IPC thread, the tray and the polling loop. It attaches a revision number when it takes the state,
/// and the receivers (the UI bridge, `tray::set_label` and `display::fit_to_frame`) drop stale revisions. It holds no lock across calls
pub fn publish(app: &AppHandle) -> Result<(), String> {
    let snapshot = app
        .state::<Revisions>()
        .snapshot(&app.state::<CoreState>().0);
    tray::set_label(app, snapshot.revision, snapshot.menu_bar);
    display::fit_to_frame(app, snapshot.revision, &snapshot.view.layout.frame);
    let update = ViewStateUpdate {
        revision: snapshot.revision,
        view: snapshot.view,
    };
    app.emit_to(
        EventTarget::webview_window(state_target(&update.view.layout.frame)),
        STATE_EVENT,
        &update,
    )
    .map_err(|e| e.to_string())?;
    #[cfg(debug_assertions)]
    eprintln!(
        "[patrol] state emitted: revision={} displayed={:?} {}",
        update.revision,
        update.view.sidebar.displayed_channel_ids,
        crate::debug::describe(&update.view)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use patrol_core::FrameView;

    use super::{is_openable, state_target};
    use crate::{PANEL, STANDARD};

    #[test]
    fn the_state_goes_to_the_webview_of_the_surface_in_the_frame() {
        let floating = FrameView::Floating {
            panel_width: 900.0,
            feed_width: 390.0,
        };
        assert_eq!(state_target(&floating), PANEL);
        assert_eq!(
            state_target(&FrameView::Standard { min_width: 700.0 }),
            STANDARD
        );
    }

    #[test]
    fn opens_http_and_https() {
        assert!(is_openable("https://github.com/acme/widgets/pull/1"));
        assert!(is_openable("http://ghes.example.test/a"));
    }

    #[test]
    fn refuses_other_schemes_and_garbage() {
        assert!(!is_openable("file:///etc/passwd"));
        assert!(!is_openable("javascript:alert(1)"));
        assert!(!is_openable("x-apple.systempreferences:"));
        assert!(!is_openable("not a url"));
    }
}

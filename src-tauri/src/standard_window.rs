//! The standard window of the standard style. The close button only hides it, and `display` destroys it on a switch to the floating style.
#![expect(
    clippy::disallowed_methods,
    reason = "The ban on showing and hiding windows protects the panel's `PanelState::visible`. The standard window has no such state, so this module shows and hides it directly"
)]

use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::revision::LatestRevision;
use crate::STANDARD;

const FALLBACK_MIN_HEIGHT: f64 = 400.0;

#[derive(Default)]
pub struct StandardWindowState {
    applied_revision: LatestRevision,
}

pub fn create(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window(STANDARD) {
        return Ok(window);
    }
    let config = crate::window_config(app, STANDARD).ok_or("no window config")?;
    let window = WebviewWindowBuilder::from_config(app, config)
        .and_then(WebviewWindowBuilder::build)
        .map_err(|e| e.to_string())?;
    Ok(window)
}

/// It does not ask `CloseRequested`
pub fn destroy(app: &AppHandle) {
    let Some(window) = app.get_webview_window(STANDARD) else {
        return;
    };
    if let Err(e) = window.destroy() {
        eprintln!("[patrol] ウィンドウを閉じられない: {e}");
    }
}

pub fn reveal(app: &AppHandle, why: &str) {
    let Some(window) = app.get_webview_window(STANDARD) else {
        return;
    };
    // A hidden app (`hide_app`) keeps its windows invisible, so it is unhidden first
    #[cfg(target_os = "macos")]
    if let Err(e) = app.show() {
        eprintln!("[patrol] アプリを再表示できない: {e}");
    }
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    let _ = window.show();
    let _ = window.set_focus();
    // `set_focus` skips a window that still reports minimized right after `unminimize`, so the app is activated here too
    #[cfg(target_os = "macos")]
    crate::panel::activate_app();
    eprintln!("[patrol] standard window shown ({why})");
}

pub fn hide(app: &AppHandle, why: &str) {
    if let Some(window) = app.get_webview_window(STANDARD) {
        let _ = window.hide();
        eprintln!("[patrol] standard window hidden ({why})");
    }
}

/// Hides the whole app, so the app that was in front before gets the focus back. The close button only hides the window (`hide`).
/// While the app is hidden, `is_visible` reads false (`NSWindow.isVisible`), so the next toggle reveals
pub fn hide_app(app: &AppHandle, why: &str) {
    #[cfg(target_os = "macos")]
    match app.hide() {
        Ok(()) => eprintln!("[patrol] app hidden ({why})"),
        Err(e) => eprintln!("[patrol] アプリを隠せない: {e}"),
    }
    #[cfg(not(target_os = "macos"))]
    hide(app, why);
}

pub fn is_visible(app: &AppHandle) -> bool {
    app.get_webview_window(STANDARD)
        .is_some_and(|window| window.is_visible().unwrap_or(false))
}

pub fn is_focused(app: &AppHandle) -> bool {
    app.get_webview_window(STANDARD)
        .is_some_and(|window| window.is_focused().unwrap_or(false))
}

pub fn fit_on_main_thread(app: &AppHandle, revision: u64, min_width: f64) {
    if !app
        .state::<StandardWindowState>()
        .applied_revision
        .admit(revision)
    {
        return;
    }
    let Some(window) = app.get_webview_window(STANDARD) else {
        return;
    };
    let min_width = min_width.ceil();
    let min_height = crate::window_config(app, STANDARD)
        .and_then(|config| config.min_height)
        .unwrap_or(FALLBACK_MIN_HEIGHT);
    if let Err(e) = window.set_min_size(Some(LogicalSize::new(min_width, min_height))) {
        eprintln!("[patrol] ウィンドウの最小幅を設定できない: {e}");
        return;
    }
    let size = window
        .inner_size()
        .and_then(|size| Ok(size.to_logical::<f64>(window.scale_factor()?)));
    if let Ok(size) = size {
        if size.width < min_width {
            let _ = window.set_size(LogicalSize::new(min_width, size.height));
        }
    }
}

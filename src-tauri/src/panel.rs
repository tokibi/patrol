//! Showing and hiding the panel. The position is "the center of the display with the mouse, with the top edge at 1/4 of the visible area" (the same as the Swift app).
#[cfg(target_os = "macos")]
mod nspanel;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::revision::LatestRevision;
use crate::PANEL;

/// The height of the panel (pt). The Swift app's `Metrics.contentHeight`. Only the width changes with the pane width
const PANEL_HEIGHT: f64 = 600.0;

/// A tray click right after the panel was hidden by losing focus counts as the rest of the same operation.
/// Pressing the tray icon takes the focus away and hides the panel, and releasing the button must not open it again.
const BLUR_CLICK_GRACE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct PanelState {
    /// Whether the panel is visible. The AppKit window state can be read only from the main thread, so
    /// the functions of this module that show and hide (`show` / `hide`) update it, and any thread can read it.
    /// So that no other path hides the panel, `nspanel::convert` sets the panel not to hide automatically when it loses focus
    visible: AtomicBool,
    blur_hidden_at: Mutex<Option<Instant>>,
    /// The nesting depth of `run_modal`. While it is above 0, losing focus does not close the panel
    modal_depth: AtomicUsize,
    /// The panel width applied last (pt). If it has not changed, the window is not touched
    fitted_width: Mutex<Option<f64>>,
    /// The revision applied to the width last. It is checked on the main thread, so a width from an older revision never resets the window
    applied_revision: LatestRevision,
}

#[cfg(target_os = "macos")]
pub fn convert_to_nspanel(app: &AppHandle) -> tauri::Result<()> {
    nspanel::convert(app)
}

/// Whether the panel is visible. Any thread can call it (`PanelState::visible`)
pub fn is_visible(app: &AppHandle) -> bool {
    app.state::<PanelState>().visible.load(Ordering::SeqCst)
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(
        clippy::disallowed_methods,
        reason = "On other platforms than macOS this hides the Tauri window directly. Only this function may hide the panel"
    )
)]
pub fn hide(app: &AppHandle, why: &str) {
    #[cfg(target_os = "macos")]
    nspanel::hide(app);
    #[cfg(not(target_os = "macos"))]
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.hide();
    }
    app.state::<PanelState>()
        .visible
        .store(false, Ordering::SeqCst);
    eprintln!("[patrol] hide ({why})");
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(
        clippy::disallowed_methods,
        reason = "On other platforms than macOS this shows the Tauri window directly. Only this function may show the panel"
    )
)]
pub fn show(app: &AppHandle, why: &str) {
    if let Err(e) = place(app) {
        eprintln!("[patrol] 位置を決められない: {e}");
    }
    #[cfg(target_os = "macos")]
    let shown = nspanel::show(app);
    #[cfg(not(target_os = "macos"))]
    let shown = app.get_webview_window(PANEL).is_some_and(|w| {
        let shown = w.show().is_ok();
        let _ = w.set_focus();
        shown
    });
    app.state::<PanelState>()
        .visible
        .store(shown, Ordering::SeqCst);
    // A window that has never been shown may not report its real size until after it is shown, so it is placed again
    if let Err(e) = place(app) {
        eprintln!("[patrol] 位置を決められない: {e}");
    }
    eprintln!("[patrol] show ({why})");
}

/// What `toggle` does
#[derive(Debug, PartialEq, Eq)]
enum Toggle {
    Hide,
    Show,
    /// It is a tray click right after losing focus, so the panel stays closed
    StayClosed,
}

/// Hides the panel if it is visible, and opens it if it is hidden. Right after it was hidden because the tray press took the focus, though, it does not open, as the click is the rest of the same operation
fn decide_toggle(visible: bool, source: &str, blur_hidden_for: Option<Duration>) -> Toggle {
    if visible {
        return Toggle::Hide;
    }
    if source == "tray" && blur_hidden_for.is_some_and(|elapsed| elapsed < BLUR_CLICK_GRACE) {
        return Toggle::StayClosed;
    }
    Toggle::Show
}

pub fn toggle(app: &AppHandle, source: &str) {
    let state = app.state::<PanelState>();
    let blur_hidden_for = state.blur_hidden_at.lock().unwrap().map(|t| t.elapsed());
    match decide_toggle(is_visible(app), source, blur_hidden_for) {
        Toggle::Hide => hide(app, &format!("{source} toggle")),
        Toggle::Show => show(app, source),
        Toggle::StayClosed => {
            eprintln!("[patrol] フォーカス喪失の直後のトレイクリックなので閉じたままにする");
        }
    }
}

pub fn on_blur(app: &AppHandle) {
    if app.state::<PanelState>().modal_depth.load(Ordering::SeqCst) > 0 {
        eprintln!("[patrol] モーダルの表示中なのでフォーカス喪失でも閉じない");
        return;
    }
    if !is_visible(app) {
        return;
    }
    *app.state::<PanelState>().blur_hidden_at.lock().unwrap() = Some(Instant::now());
    hide(app, "focus lost");
}

/// Keeps the panel open while a modal that takes the key, such as a file chooser, is showing.
/// When the modal takes the key, `on_blur` is called, and the panel would close in the middle of the operation.
/// The app may be inactive, so it activates the app first to bring the modal to the front.
/// When the modal closes, if the panel is open, it gives the key back (the Swift app's `runModal`). Call it on the main thread
pub fn run_modal<T>(app: &AppHandle, body: impl FnOnce() -> T) -> T {
    struct Depth<'a>(&'a AppHandle);
    impl Drop for Depth<'_> {
        fn drop(&mut self) {
            let depth = self.0.state::<PanelState>();
            if depth.modal_depth.fetch_sub(1, Ordering::SeqCst) == 1 && is_visible(self.0) {
                #[cfg(target_os = "macos")]
                nspanel::make_key(self.0);
            }
        }
    }
    app.state::<PanelState>()
        .modal_depth
        .fetch_add(1, Ordering::SeqCst);
    let _depth = Depth(app);
    #[cfg(target_os = "macos")]
    nspanel::activate_app();
    body()
}

/// Fits the window to the panel width that the core published. It is called from `ipc::publish` every time the width changes,
/// for example by dragging a pane width or opening and closing the activity. Any thread can call it, and it does not wait for the main thread to finish.
/// The application is handed to the main thread, and the check of `revision` (the revision that `Revisions::snapshot` attached) also happens there.
/// The main thread decides the order of the applications, so a width from an older revision never overwrites a width from a newer one
pub fn fit_to_width(app: &AppHandle, revision: u64, panel_width: f64) {
    let on_main = app.clone();
    if let Err(e) =
        app.run_on_main_thread(move || fit_on_main_thread(&on_main, revision, panel_width))
    {
        eprintln!("[patrol] パネルの大きさをメインスレッドへ渡せない: {e}");
    }
}

/// The body of `fit_to_width`. The width is rounded up to an integer pt (the Swift app's `integral`).
/// While the panel is visible, it moves it to the horizontal center of the display it is on, keeping the top edge position
fn fit_on_main_thread(app: &AppHandle, revision: u64, panel_width: f64) {
    if !app.state::<PanelState>().applied_revision.admit(revision) {
        return;
    }
    let width = panel_width.ceil();
    let resized = resize_if_changed(&app.state::<PanelState>().fitted_width, width, || {
        let win = app.get_webview_window(PANEL).ok_or("no panel")?;
        win.set_size(tauri::LogicalSize::new(width, PANEL_HEIGHT))
            .map_err(|e| e.to_string())
    });
    match resized {
        Ok(false) => return,
        Ok(true) => {}
        Err(e) => {
            eprintln!("[patrol] パネルの大きさを変えられない: {e}");
            return;
        }
    }
    let Some(win) = app.get_webview_window(PANEL) else {
        return;
    };
    // A hidden panel is placed by `place` the next time it is shown
    if !is_visible(app) {
        return;
    }
    if let Err(e) = recenter_keeping_top(&win) {
        eprintln!("[patrol] パネルを置き直せない: {e}");
    }
}

/// Calls `resize` only when `width` differs from the width applied last, and remembers the width only when it succeeds.
/// If a failed width were remembered, the next call with the same width would do nothing and the window would stay at a different width.
/// `resize` may wait for the main thread to finish, so do not call it while holding the lock.
/// The return value is whether the window size changed
fn resize_if_changed(
    fitted: &Mutex<Option<f64>>,
    width: f64,
    resize: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    if *fitted.lock().unwrap() == Some(width) {
        return Ok(false);
    }
    resize()?;
    *fitted.lock().unwrap() = Some(width);
    Ok(true)
}

/// Keeps the y coordinate of the top edge and moves the panel to the horizontal center of the visible area of the display it is on
fn recenter_keeping_top(win: &tauri::WebviewWindow) -> Result<(), String> {
    let monitor = win
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("no monitor")?;
    let top = win.outer_position().map_err(|e| e.to_string())?.y;
    let size = win.outer_size().map_err(|e| e.to_string())?;
    let work_area = *monitor.work_area();
    let x = centered_x(work_area.position.x, work_area.size.width, size.width);
    win.set_position(PhysicalPosition::new(x, top))
        .map_err(|e| e.to_string())
}

/// The x coordinate of the left edge when the panel is placed at the horizontal center of the visible area
fn centered_x(area_x: i32, area_width: u32, width: u32) -> i32 {
    area_x + (area_width as i32 - width as i32) / 2
}

/// Places the panel at the center of the display with the mouse, with the top edge at 1/4 of the height of the visible area. The coordinates are physical pixels of the virtual desktop.
fn place(app: &AppHandle) -> Result<(), String> {
    let win = app.get_webview_window(PANEL).ok_or("no panel")?;
    let cursor = app.cursor_position().map_err(|e| e.to_string())?;
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .map_err(|e| e.to_string())?
        .or(app.primary_monitor().map_err(|e| e.to_string())?)
        .ok_or("no monitor")?;
    let wa = *monitor.work_area();
    let target = |size: PhysicalSize<u32>| {
        PhysicalPosition::new(
            centered_x(wa.position.x, wa.size.width, size.width),
            wa.position.y + wa.size.height as i32 / 4,
        )
    };
    let size = || -> Result<PhysicalSize<u32>, String> {
        let size = win.outer_size().map_err(|e| e.to_string())?;
        if size.width > 0 && size.height > 0 {
            return Ok(size);
        }
        // Before the window is realized it can return 0x0, so the configured size stands in
        let c = &app.config().app.windows[0];
        Ok(tauri::LogicalSize::new(c.width, c.height).to_physical(monitor.scale_factor()))
    };
    let before = size()?;
    win.set_position(target(before))
        .map_err(|e| e.to_string())?;
    // Moving to a display with a different scale can change the size, so it places the panel again with the size after the move
    let after = size()?;
    if after != before {
        win.set_position(target(after)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Mutex;
    use std::time::Duration;

    use super::{centered_x, decide_toggle, resize_if_changed, Toggle, BLUR_CLICK_GRACE};

    #[test]
    fn centered_x_puts_the_panel_in_the_middle_of_the_work_area() {
        assert_eq!(centered_x(0, 2000, 1000), 500);
    }

    #[test]
    fn centered_x_follows_a_display_that_is_not_at_the_origin() {
        assert_eq!(centered_x(-1920, 1920, 1000), -1460);
    }

    #[test]
    fn centered_x_may_be_left_of_the_work_area_when_the_panel_is_wider() {
        assert_eq!(centered_x(0, 800, 1000), -100);
    }

    #[test]
    fn toggling_a_visible_panel_hides_it_whatever_the_source() {
        assert_eq!(decide_toggle(true, "tray", None), Toggle::Hide);
        assert_eq!(decide_toggle(true, "shortcut", None), Toggle::Hide);
    }

    #[test]
    fn toggling_a_hidden_panel_shows_it() {
        assert_eq!(decide_toggle(false, "tray", None), Toggle::Show);
        assert_eq!(decide_toggle(false, "shortcut", None), Toggle::Show);
    }

    #[test]
    fn a_tray_click_right_after_a_blur_hide_keeps_the_panel_closed() {
        let just_now = Some(BLUR_CLICK_GRACE / 2);
        assert_eq!(decide_toggle(false, "tray", just_now), Toggle::StayClosed);
        // A shortcut is not the rest of the same operation
        assert_eq!(decide_toggle(false, "shortcut", just_now), Toggle::Show);
    }

    #[test]
    fn a_tray_click_after_the_grace_period_opens_the_panel() {
        let later = Some(BLUR_CLICK_GRACE + Duration::from_millis(1));
        assert_eq!(decide_toggle(false, "tray", later), Toggle::Show);
    }

    #[test]
    fn a_failed_resize_is_retried_at_the_same_width() {
        let fitted = Mutex::new(None);
        let calls = Cell::new(0);

        let first = resize_if_changed(&fitted, 900.0, || {
            calls.set(calls.get() + 1);
            Err("set_size に失敗".to_owned())
        });
        let second = resize_if_changed(&fitted, 900.0, || {
            calls.set(calls.get() + 1);
            Ok(())
        });

        assert!(first.is_err());
        assert_eq!(second, Ok(true));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_resized_width_is_not_applied_again() {
        let fitted = Mutex::new(None);
        let calls = Cell::new(0);
        let resize = || {
            calls.set(calls.get() + 1);
            Ok(())
        };

        assert_eq!(resize_if_changed(&fitted, 900.0, resize), Ok(true));
        assert_eq!(resize_if_changed(&fitted, 900.0, resize), Ok(false));
        assert_eq!(resize_if_changed(&fitted, 960.0, resize), Ok(true));
        assert_eq!(calls.get(), 2);
    }
}

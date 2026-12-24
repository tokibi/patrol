//! Shows the app in the floating or the standard window style (`Effect::ApplyWindowStyle`), and routes the shortcut, the tray and a Dock click to that surface.
use std::sync::Mutex;

use patrol_core::shell_settings::WindowStyle;
use patrol_core::FrameView;
use tauri::AppHandle;
use tauri::Manager;

use crate::revision::Revisions;
use crate::{panel, standard_window, CoreState};

#[derive(Default)]
pub struct WindowStyleState {
    applied: Mutex<Option<WindowStyle>>,
}

pub fn style(app: &AppHandle) -> WindowStyle {
    app.state::<WindowStyleState>()
        .applied
        .lock()
        .unwrap()
        .unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
enum StandardToggle {
    Hide,
    Reveal,
}

fn decide_standard_toggle(visible: bool, focused: bool) -> StandardToggle {
    if visible && focused {
        StandardToggle::Hide
    } else {
        StandardToggle::Reveal
    }
}

pub fn apply(app: &AppHandle, style: WindowStyle) {
    run_on_main(app, move |app| apply_on_main_thread(app, style));
}

fn apply_on_main_thread(app: &AppHandle, style: WindowStyle) {
    let at_startup = app
        .state::<WindowStyleState>()
        .applied
        .lock()
        .unwrap()
        .is_none();
    let snapshot = app
        .state::<Revisions>()
        .snapshot(&app.state::<CoreState>().0);
    eprintln!("[patrol] window style: {style:?} (startup: {at_startup})");
    // The style is recorded only after its surface exists, so a failure leaves the previous style and its surface in use
    match style {
        WindowStyle::Floating => {
            if let Err(e) = panel::ensure(app) {
                eprintln!("[patrol] パネルを作れない: {e}");
                return;
            }
            record(app, style);
            set_activation_policy(app, true);
            if let FrameView::Floating { panel_width, .. } = snapshot.view.layout.frame {
                panel::fit_on_main_thread(app, snapshot.revision, panel_width);
            }
            // The panel is created before the window is destroyed, so the app never has zero windows (that would end the app)
            standard_window::destroy(app);
            // At startup the panel stays closed. On a switch it opens, so the user sees where the app went
            if !at_startup {
                panel::show(app, "window style");
            }
        }
        WindowStyle::Standard => {
            let window = match standard_window::create(app) {
                Ok(window) => window,
                Err(e) => {
                    eprintln!("[patrol] ウィンドウを作れない: {e}");
                    return;
                }
            };
            record(app, style);
            panel::hide(app, "window style");
            set_activation_policy(app, false);
            if let FrameView::Standard { min_width } = snapshot.view.layout.frame {
                standard_window::fit_on_main_thread(app, snapshot.revision, min_width);
            }
            // The window is always new here (a switch to the floating style destroys it), so it is centered at its final width
            let _ = window.center();
            standard_window::reveal(app, "window style");
        }
    }
}

fn record(app: &AppHandle, style: WindowStyle) {
    *app.state::<WindowStyleState>().applied.lock().unwrap() = Some(style);
}

/// The floating style has no Dock icon and no app menu (`Accessory`), and the standard style has a Dock icon and the app menu (`Regular`)
fn set_activation_policy(app: &AppHandle, accessory: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if accessory {
            tauri::ActivationPolicy::Accessory
        } else {
            tauri::ActivationPolicy::Regular
        };
        if let Err(e) = app.set_activation_policy(policy) {
            eprintln!("[patrol] アクティベーションポリシーを変えられない: {e}");
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, accessory);
}

pub fn fit_to_frame(app: &AppHandle, revision: u64, frame: &FrameView) {
    let frame = frame.clone();
    run_on_main(app, move |app| match frame {
        FrameView::Floating { panel_width, .. } => {
            panel::fit_on_main_thread(app, revision, panel_width)
        }
        FrameView::Standard { min_width } => {
            standard_window::fit_on_main_thread(app, revision, min_width)
        }
    });
}

pub fn toggle(app: &AppHandle, source: &str) {
    match style(app) {
        WindowStyle::Floating => panel::toggle(app, source),
        WindowStyle::Standard => {
            let source = source.to_owned();
            run_on_main(app, move |app| {
                match decide_standard_toggle(
                    standard_window::is_visible(app),
                    standard_window::is_focused(app),
                ) {
                    StandardToggle::Hide => {
                        standard_window::hide_app(app, &format!("{source} toggle"))
                    }
                    StandardToggle::Reveal => standard_window::reveal(app, &source),
                }
            });
        }
    }
}

#[cfg(debug_assertions)]
pub fn open(app: &AppHandle, source: &str) {
    match style(app) {
        WindowStyle::Floating => {
            if !panel::is_visible(app) {
                panel::show(app, source);
            }
        }
        WindowStyle::Standard => reveal_standard(app, source),
    }
}

#[cfg(target_os = "macos")]
pub fn reopen(app: &AppHandle) {
    if style(app) == WindowStyle::Standard {
        reveal_standard(app, "reopen");
    }
}

pub fn reveal_standard(app: &AppHandle, why: &str) {
    let why = why.to_owned();
    run_on_main(app, move |app| standard_window::reveal(app, &why));
}

fn run_on_main(app: &AppHandle, task: impl FnOnce(&AppHandle) + Send + 'static) {
    let on_main = app.clone();
    if let Err(e) = app.run_on_main_thread(move || task(&on_main)) {
        eprintln!("[patrol] メインスレッドへ渡せない: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::{decide_standard_toggle, StandardToggle};

    #[test]
    fn a_standard_window_the_user_is_looking_at_is_hidden() {
        assert_eq!(decide_standard_toggle(true, true), StandardToggle::Hide);
    }

    #[test]
    fn a_hidden_standard_window_is_revealed() {
        assert_eq!(decide_standard_toggle(false, false), StandardToggle::Reveal);
    }

    #[test]
    fn a_visible_standard_window_behind_another_app_is_brought_to_the_front() {
        assert_eq!(decide_standard_toggle(true, false), StandardToggle::Reveal);
    }
}

//! Shows the app as the menu bar panel or the regular window (`Effect::ApplyDisplayMode`), and routes the shortcut, the tray and a Dock click to that surface.
use std::sync::Mutex;

use patrol_core::shell_settings::DisplayMode;
use patrol_core::FrameView;
use tauri::AppHandle;
use tauri::Manager;

use crate::revision::Revisions;
use crate::{main_window, panel, CoreState};

#[derive(Default)]
pub struct DisplayState {
    applied: Mutex<Option<DisplayMode>>,
}

pub fn mode(app: &AppHandle) -> DisplayMode {
    app.state::<DisplayState>()
        .applied
        .lock()
        .unwrap()
        .unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
enum WindowToggle {
    Hide,
    Reveal,
}

fn decide_window_toggle(visible: bool, focused: bool) -> WindowToggle {
    if visible && focused {
        WindowToggle::Hide
    } else {
        WindowToggle::Reveal
    }
}

pub fn apply(app: &AppHandle, mode: DisplayMode) {
    run_on_main(app, move |app| apply_on_main_thread(app, mode));
}

fn apply_on_main_thread(app: &AppHandle, mode: DisplayMode) {
    let at_startup = app
        .state::<DisplayState>()
        .applied
        .lock()
        .unwrap()
        .replace(mode)
        .is_none();
    let snapshot = app
        .state::<Revisions>()
        .snapshot(&app.state::<CoreState>().0);
    eprintln!("[patrol] display mode: {mode:?} (startup: {at_startup})");
    match mode {
        DisplayMode::Panel => {
            if let Err(e) = panel::ensure(app) {
                eprintln!("[patrol] パネルを作れない: {e}");
                return;
            }
            set_activation_policy(app, true);
            if let FrameView::Panel { panel_width, .. } = snapshot.view.layout.frame {
                panel::fit_on_main_thread(app, snapshot.revision, panel_width);
            }
            // The panel is created before the window is destroyed, so the app never has zero windows (that would end the app)
            main_window::destroy(app);
            // At startup the panel stays closed. On a switch it opens, so the user sees where the app went
            if !at_startup {
                panel::show(app, "display mode");
            }
        }
        DisplayMode::Window => {
            panel::hide(app, "display mode");
            set_activation_policy(app, false);
            if let Err(e) = main_window::create(app) {
                eprintln!("[patrol] ウィンドウを作れない: {e}");
                return;
            }
            if let FrameView::Window { min_width } = snapshot.view.layout.frame {
                main_window::fit_on_main_thread(app, snapshot.revision, min_width);
            }
            main_window::reveal(app, "display mode");
        }
    }
}

/// Panel mode has no Dock icon and no app menu (`Accessory`), and Window mode has a Dock icon and the app menu (`Regular`)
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
        FrameView::Panel { panel_width, .. } => {
            panel::fit_on_main_thread(app, revision, panel_width)
        }
        FrameView::Window { min_width } => {
            main_window::fit_on_main_thread(app, revision, min_width)
        }
    });
}

pub fn toggle(app: &AppHandle, source: &str) {
    match mode(app) {
        DisplayMode::Panel => panel::toggle(app, source),
        DisplayMode::Window => {
            let source = source.to_owned();
            run_on_main(app, move |app| {
                match decide_window_toggle(
                    main_window::is_visible(app),
                    main_window::is_focused(app),
                ) {
                    WindowToggle::Hide => main_window::hide(app, &format!("{source} toggle")),
                    WindowToggle::Reveal => main_window::reveal(app, &source),
                }
            });
        }
    }
}

#[cfg(debug_assertions)]
pub fn open(app: &AppHandle, source: &str) {
    match mode(app) {
        DisplayMode::Panel => {
            if !panel::is_visible(app) {
                panel::show(app, source);
            }
        }
        DisplayMode::Window => reveal_window(app, source),
    }
}

pub fn reopen(app: &AppHandle) {
    if mode(app) == DisplayMode::Window {
        reveal_window(app, "reopen");
    }
}

pub fn reveal_window(app: &AppHandle, why: &str) {
    let why = why.to_owned();
    run_on_main(app, move |app| main_window::reveal(app, &why));
}

fn run_on_main(app: &AppHandle, task: impl FnOnce(&AppHandle) + Send + 'static) {
    let on_main = app.clone();
    if let Err(e) = app.run_on_main_thread(move || task(&on_main)) {
        eprintln!("[patrol] メインスレッドへ渡せない: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::{decide_window_toggle, WindowToggle};

    #[test]
    fn a_window_the_user_is_looking_at_is_hidden() {
        assert_eq!(decide_window_toggle(true, true), WindowToggle::Hide);
    }

    #[test]
    fn a_hidden_window_is_revealed() {
        assert_eq!(decide_window_toggle(false, false), WindowToggle::Reveal);
    }

    #[test]
    fn a_visible_window_behind_another_app_is_brought_to_the_front() {
        assert_eq!(decide_window_toggle(true, false), WindowToggle::Reveal);
    }
}

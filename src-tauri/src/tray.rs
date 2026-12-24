//! The status item in the menu bar (the status item part of the Swift app's `AppController`).
//! It sets the label image, interprets left clicks, and handles the right-click menu (the version line, `今すぐ同期` and quit).
//! The layout of the label and the interpretation of clicks are in `menu_bar_label`, and the drawing is in `menu_bar_label::appkit`.
//! It receives the connection to the core through `StatusItemCallbacks` (the caller does the wiring).
use std::sync::Mutex;

use patrol_core::ids::ChannelId;
use patrol_core::locale::Locale;
use patrol_core::shell_settings::WindowStyle;
use patrol_core::{Action, MenuBarState};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, PhysicalPosition, Rect, Wry,
};

use crate::copy::{self, Build, MenuText};
use crate::menu_bar_label::{self, SegmentHit};
use crate::revision::{LatestRevision, Revisions};
use crate::{display, ipc, panel, standard_window, CoreState};

const TRAY_ID: &str = "main";
const MENU_REFRESH: &str = "refresh";
const MENU_QUIT: &str = "quit";

/// The connection from the status item to the core
pub struct StatusItemCallbacks {
    /// The channels the panel shows now.
    /// They decide whether a click switches the display scope, and whether it closes an open panel
    pub displayed_channels: Box<dyn Fn() -> Vec<ChannelId> + Send + Sync>,
    /// Selects the channel when its segment is clicked (the Swift app's `state.setSelectedChannel`)
    pub on_select: Box<dyn Fn(ChannelId) + Send + Sync>,
    /// `今すぐ同期` in the right-click menu (the Swift app's `refreshNow`)
    pub on_refresh: Box<dyn Fn() + Send + Sync>,
}

impl StatusItemCallbacks {
    /// Connects to the core. Selecting and syncing are called as core operations (`SelectChannel` / `RefreshNow`)
    pub fn for_core(app: &AppHandle) -> Self {
        let reader = app.clone();
        let selector = app.clone();
        let refresher = app.clone();
        Self {
            displayed_channels: Box::new(move || {
                let core = reader.state::<CoreState>();
                #[expect(
                    clippy::disallowed_methods,
                    reason = "Only reads the displayed channels to decide on the click and does not show them on screen. Revision order does not matter"
                )]
                let view = core.0.lock().unwrap().view();
                view.sidebar.displayed_channel_ids
            }),
            on_select: Box::new(move |channel_id| {
                dispatch(&selector, Action::SelectChannel { channel_id });
            }),
            on_refresh: Box::new(move || dispatch(&refresher, Action::RefreshNow)),
        }
    }
}

fn dispatch(app: &AppHandle, action: Action) {
    if let Err(error) = ipc::apply(app, action) {
        eprintln!("[patrol] メニューバーからの操作に失敗: {error}");
    }
}

/// The image width of the label set last, and the click hit ranges of the segments
#[derive(Default)]
struct Geometry {
    width: f64,
    hits: Vec<SegmentHit>,
}

struct StatusItem {
    callbacks: StatusItemCallbacks,
    refresh_item: MenuItem<Wry>,
    quit_item: MenuItem<Wry>,
    geometry: Mutex<Geometry>,
    /// The revision applied to the label last. It is checked on the main thread, so an old revision never overwrites the label of a new one
    #[cfg_attr(
        not(target_os = "macos"),
        expect(
            dead_code,
            reason = "The label is drawn only on macOS, and only the drawing reads it"
        )
    )]
    applied: LatestRevision,
}

pub fn build(app: &App, callbacks: StatusItemCallbacks) -> tauri::Result<()> {
    let text = MenuText::of(app.state::<CoreState>().0.lock().unwrap().locale());
    let refresh_item = MenuItem::with_id(app, MENU_REFRESH, text.refresh, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, text.quit, true, Some("CmdOrCtrl+Q"))?;
    let build = Build::of_identifier(&app.config().identifier);
    let version = app.package_info().version.to_string();
    let version_item = MenuItem::new(
        app,
        copy::version_line(build, &version),
        false,
        None::<&str>,
    )?;
    // If `statusItem.menu` were always set, even a left click would show the menu, so a left click does not show it. A right click shows the menu
    let menu = Menu::with_items(
        app,
        &[
            &refresh_item,
            &PredefinedMenuItem::separator(app)?,
            &version_item,
            &quit_item,
        ],
    )?;
    app.manage(StatusItem {
        callbacks,
        refresh_item,
        quit_item,
        geometry: Mutex::default(),
        applied: LatestRevision::default(),
    });
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon)
        .tooltip("Patrol")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_REFRESH => (app.state::<StatusItem>().callbacks.on_refresh)(),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                rect,
                ..
            } = event
            {
                on_left_click(tray.app_handle(), position, rect);
            }
        })
        .build(app)?;
    // If there is a saved snapshot, it shows its counts without waiting for the first polling
    let initial = app
        .state::<Revisions>()
        .snapshot(&app.state::<CoreState>().0);
    set_label(app.handle(), initial.revision, initial.menu_bar);
    Ok(())
}

/// Replaces the text of the right-click menu to match the language (`Effect::ApplyLocale`)
pub fn apply_locale(app: &AppHandle, locale: Locale) {
    let item = app.state::<StatusItem>();
    let text = MenuText::of(locale);
    if let Err(error) = item
        .refresh_item
        .set_text(text.refresh)
        .and_then(|()| item.quit_item.set_text(text.quit))
    {
        eprintln!("[patrol] メニューの文言を切り替えられない: {error}");
    }
}

/// Redraws the label and sets it on the status item. Any thread can call it.
/// `revision` is the revision that `Revisions::snapshot` attached. If it is older than the revision already applied, it does nothing (the check happens on the main thread).
/// Outside macOS there is no drawing, and the icon stays as it was at startup
pub fn set_label(app: &AppHandle, revision: u64, label: MenuBarState) {
    #[cfg(target_os = "macos")]
    if let Err(error) = apply_label(app, revision, label) {
        eprintln!("[patrol] メニューバーのラベルを設定できない: {error}");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, revision, label);
}

#[cfg(target_os = "macos")]
fn apply_label(app: &AppHandle, revision: u64, label: MenuBarState) -> Result<(), String> {
    use objc2::MainThreadMarker;

    let tray = app.tray_by_id(TRAY_ID).ok_or("トレイがない")?;
    let applier = app.clone();
    // The drawing and setting it on the button happen on the main thread (`with_inner_tray_icon` runs on the main thread).
    // The revision check and the update of the click hit ranges also happen inside the same main thread as setting the image, so this code decides the order of the applications.
    // Tauri's tray API reads an image at 1 pixel = 1 pt, so a 2x image would be twice as large, and a 1x image would be blurry.
    // The label is an NSImage with a size in pt, so it is set directly on the AppKit button
    let applied = tray
        .with_inner_tray_icon(move |inner| -> Result<bool, String> {
            let item = applier.state::<StatusItem>();
            if !item.applied.admit(revision) {
                return Ok(false);
            }
            let button = inner.ns_status_item().ok_or("ステータスアイテムがない")?;
            let mtm = MainThreadMarker::new().ok_or("メインスレッドではない")?;
            let rendered = menu_bar_label::appkit::render(&label);
            button
                .button(mtm)
                .ok_or("ステータスアイテムのボタンがない")?
                .setImage(Some(&rendered.image));
            #[cfg(debug_assertions)]
            eprintln!(
                "[patrol] メニューバーのラベル: 版 {revision}、幅 {:.2}pt、範囲 {:?}",
                rendered.width, rendered.hits
            );
            let mut geometry = item.geometry.lock().unwrap();
            geometry.width = rendered.width;
            geometry.hits = rendered.hits;
            Ok(true)
        })
        .map_err(|error| error.to_string())??;
    if !applied {
        return Ok(());
    }
    // Call it after the image. tray-icon receives clicks in a view laid over the button, and it fits that view to the button
    // only inside its own setter. `set_title` is also one of the setters, so the whole button stays clickable even when the width changes
    tray.set_title(None::<&str>)
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// The left click of `statusItemClicked`. It selects the segment and toggles the panel (or only selects).
/// The standard window is never closed by a click, only brought to the front
fn on_left_click(app: &AppHandle, position: PhysicalPosition<f64>, rect: Rect) {
    let item = app.state::<StatusItem>();
    let clicked = clicked_channel(app, &item, position, rect);
    let standard = display::style(app) == WindowStyle::Standard;
    let visible = if standard {
        standard_window::is_visible(app)
    } else {
        panel::is_visible(app)
    };
    let displayed = (item.callbacks.displayed_channels)();
    let outcome = menu_bar_label::resolve_click(clicked, &displayed, visible);
    if let Some(channel_id) = outcome.select {
        (item.callbacks.on_select)(channel_id);
    }
    if standard {
        display::reveal_standard(app, "tray");
    } else if outcome.toggle_panel {
        panel::toggle(app, "tray");
    }
}

/// Converts the click position (physical screen coordinates) to button then image coordinates, and resolves it to a channel segment
fn clicked_channel(
    app: &AppHandle,
    item: &StatusItem,
    position: PhysicalPosition<f64>,
    rect: Rect,
) -> Option<ChannelId> {
    let scale = app
        .monitor_from_point(position.x, position.y)
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor());
    let origin = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    let geometry = item.geometry.lock().unwrap();
    menu_bar_label::hit_test(
        &geometry.hits,
        geometry.width,
        size.width / scale,
        (position.x - origin.x) / scale,
    )
}

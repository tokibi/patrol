//! Throwaway spike: can Tauri v2 reproduce Patrol's OS integration on macOS and Windows?
//! Not production code. See ../README.md for what each piece checks.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod badge;
#[cfg(target_os = "macos")]
mod mac;

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

const PANEL: &str = "panel";
const TRAY: &str = "main";
const DEFAULT_SHORTCUT: &str = "CommandOrControl+Alt+P";
/// A tray click that lands this soon after a blur-hide is the same gesture: the press on the
/// icon took the focus away (hiding the panel) and the release must not reopen it.
const BLUR_CLICK_GRACE: Duration = Duration::from_millis(400);

static STARTED: OnceLock<Instant> = OnceLock::new();
static LOG_FILE: OnceLock<Mutex<File>> = OnceLock::new();

fn log(app: &AppHandle, msg: impl AsRef<str>) {
    let secs = STARTED.get().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
    let line = format!("[{secs:>8.3}s] {}", msg.as_ref());
    eprintln!("{line}");
    if let Some(file) = LOG_FILE.get() {
        let mut f = file.lock().unwrap();
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
    let _ = app.emit("log", line);
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
enum MacPanel {
    /// A plain Tauri window with alwaysOnTop + visibleOnAllWorkspaces.
    #[default]
    Window,
    /// The same window converted to a nonactivating NSPanel (tauri-nspanel).
    Nspanel,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
enum CountStyle {
    /// Text next to the tray icon (macOS menu bar, Linux appindicator label). Windows ignores it.
    #[default]
    Title,
    /// Total drawn into the icon image + per-channel tooltip. Works everywhere.
    Badge,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
struct Settings {
    mac_panel: MacPanel,
}

/// One channel's part of the menu bar label, as an x range in the label image (points).
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct SegmentHit {
    channel_id: String,
    start: f64,
    end: f64,
}

/// What the tray click needs to resolve a channel, like AppController.menuBarSegmentHits.
#[derive(Default)]
struct TrayLabel {
    width_pt: f64,
    hits: Vec<SegmentHit>,
    selected: Option<String>,
}

struct Spike {
    tray_label: Mutex<TrayLabel>,
    blur_hidden_at: Mutex<Option<Instant>>,
    shortcut: Mutex<Option<String>>,
    settings: Mutex<Settings>,
    last_counts: Mutex<(Vec<ChannelCount>, CountStyle)>,
    user_notify: Arc<dyn user_notify::NotificationManager>,
}

fn settings_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("spike-settings.json"))
}

fn load_settings(app: &AppHandle) -> Settings {
    settings_path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn mac_panel_mode(app: &AppHandle) -> MacPanel {
    app.state::<Spike>().settings.lock().unwrap().mac_panel
}

// ---------------------------------------------------------------- panel show / hide / toggle

fn panel_visible(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    if mac_panel_mode(app) == MacPanel::Nspanel {
        return mac::is_visible(app);
    }
    app.get_webview_window(PANEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

fn hide_panel(app: &AppHandle, why: &str) {
    #[cfg(target_os = "macos")]
    if mac_panel_mode(app) == MacPanel::Nspanel {
        mac::hide(app);
        log(app, format!("hide ({why})"));
        return;
    }
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.hide();
    }
    log(app, format!("hide ({why})"));
}

fn place(app: &AppHandle, why: &str) {
    match place_on_cursor_monitor(app) {
        Ok(p) => {
            log(app, format!("place ({why}): {}", p.describe()));
            let _ = app.emit("placement", &p);
        }
        Err(e) => log(app, format!("place failed: {e}")),
    }
}

fn show_panel(app: &AppHandle, why: &str) {
    let Some(win) = app.get_webview_window(PANEL) else { return };
    place(app, why);
    #[cfg(target_os = "macos")]
    if mac_panel_mode(app) == MacPanel::Nspanel {
        mac::show(app);
        log(app, format!("show ({why}) as NSPanel"));
        place(app, &format!("{why}, again after show"));
        recheck_placement_later(app);
        return;
    }
    let _ = win.show();
    let _ = win.set_focus();
    log(app, format!("show ({why})"));
    // A window that was never shown reports 0x0 on Linux, and showing it on a monitor with
    // another scale factor resizes it on Windows, so centre it again with the real size.
    place(app, &format!("{why}, again after show"));
    recheck_placement_later(app);
}

/// Moving a hidden window onto a monitor with another scale factor can resize it only once it is
/// shown (WM_DPICHANGED on Windows). Read the real frame again after showing to catch that.
fn recheck_placement_later(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(w) = h.get_webview_window(PANEL) else { return };
            let (Ok(pos), Ok(size)) = (w.outer_position(), w.outer_size()) else { return };
            log(
                &h,
                format!(
                    "after show: pos=({}, {}) size={}x{} scale={:.2}",
                    pos.x,
                    pos.y,
                    size.width,
                    size.height,
                    w.scale_factor().unwrap_or(0.0)
                ),
            );
        });
    });
}

fn toggle(app: &AppHandle, source: &str) {
    if panel_visible(app) {
        hide_panel(app, &format!("{source} toggle"));
        return;
    }
    if source == "tray" {
        let hidden_at = *app.state::<Spike>().blur_hidden_at.lock().unwrap();
        if let Some(t) = hidden_at {
            let dt = t.elapsed();
            if dt < BLUR_CLICK_GRACE {
                log(
                    app,
                    format!("tray click {}ms after blur-hide: treated as close", dt.as_millis()),
                );
                return;
            }
        }
    }
    show_panel(app, source);
}

fn on_blur(app: &AppHandle) {
    if !panel_visible(app) {
        return;
    }
    *app.state::<Spike>().blur_hidden_at.lock().unwrap() = Some(Instant::now());
    hide_panel(app, "focus lost");
}

#[derive(Serialize, Clone, Debug)]
struct Placement {
    cursor: (f64, f64),
    monitor: String,
    scale: f64,
    work_area: (i32, i32, u32, u32),
    size_before: (u32, u32),
    size_after: (u32, u32),
    position: (i32, i32),
}

impl Placement {
    fn describe(&self) -> String {
        format!(
            "cursor=({:.0}, {:.0}) monitor={} scale={:.2} work=({}, {}, {}x{}) size={}x{}{} -> pos=({}, {})",
            self.cursor.0,
            self.cursor.1,
            self.monitor,
            self.scale,
            self.work_area.0,
            self.work_area.1,
            self.work_area.2,
            self.work_area.3,
            self.size_before.0,
            self.size_before.1,
            if self.size_after != self.size_before {
                format!(" (resized to {}x{} after move)", self.size_after.0, self.size_after.1)
            } else {
                String::new()
            },
            self.position.0,
            self.position.1,
        )
    }
}

/// Patrol's rule: horizontally centred on the display under the mouse, top edge at 1/4 of the
/// visible area. Everything here is in physical pixels of the virtual desktop.
fn place_on_cursor_monitor(app: &AppHandle) -> Result<Placement, String> {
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
            wa.position.x + (wa.size.width as i32 - size.width as i32) / 2,
            wa.position.y + wa.size.height as i32 / 4,
        )
    };
    // GTK reports 0x0 until the window is realized; fall back to the configured size.
    let size = || -> Result<PhysicalSize<u32>, String> {
        Ok(match win.outer_size().map_err(|e| e.to_string())? {
            s if s.width > 0 && s.height > 0 => s,
            _ => {
                let c = &app.config().app.windows[0];
                tauri::LogicalSize::new(c.width, c.height).to_physical(monitor.scale_factor())
            }
        })
    };
    let before = size()?;
    let mut pos = target(before);
    win.set_position(pos).map_err(|e| e.to_string())?;
    let after = size()?;
    if after != before {
        pos = target(after);
        win.set_position(pos).map_err(|e| e.to_string())?;
    }
    Ok(Placement {
        cursor: (cursor.x, cursor.y),
        monitor: monitor.name().cloned().unwrap_or_else(|| "?".into()),
        scale: monitor.scale_factor(),
        work_area: (wa.position.x, wa.position.y, wa.size.width, wa.size.height),
        size_before: (before.width, before.height),
        size_after: (after.width, after.height),
        position: (pos.x, pos.y),
    })
}

// ---------------------------------------------------------------- tray counts

#[derive(Serialize, Deserialize, Clone, Debug)]
struct ChannelCount {
    name: String,
    glyph: String,
    count: u32,
}

fn apply_counts(app: &AppHandle, counts: &[ChannelCount], style: CountStyle) -> Result<String, String> {
    let tray = app.tray_by_id(TRAY).ok_or("no tray")?;
    let total: u32 = counts.iter().map(|c| c.count).sum();
    let tooltip = std::iter::once("Patrol spike".to_string())
        .chain(counts.iter().map(|c| format!("{} {}: {}", c.glyph, c.name, c.count)))
        .collect::<Vec<_>>()
        .join("\n");
    tray.set_tooltip(Some(&tooltip)).map_err(|e| e.to_string())?;
    match style {
        CountStyle::Title => {
            let title = counts
                .iter()
                .filter(|c| c.count > 0)
                .map(|c| format!("{}{}", c.glyph, c.count))
                .collect::<Vec<_>>()
                .join("  ");
            tray.set_icon_templated(Some(badge::tray_icon(None))).map_err(|e| e.to_string())?;
            tray.set_title(if title.is_empty() { None } else { Some(&title) })
                .map_err(|e| e.to_string())?;
            Ok(format!("title=\"{title}\" (Windows shows no title text)"))
        }
        CountStyle::Badge => {
            tray.set_title(None::<&str>).map_err(|e| e.to_string())?;
            tray.set_icon(Some(badge::tray_icon(Some(total)))).map_err(|e| e.to_string())?;
            Ok(format!("badge total={total}"))
        }
    }
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
fn hide(app: AppHandle) {
    hide_panel(&app, "Esc");
}

#[tauri::command]
fn set_counts(app: AppHandle, counts: Vec<ChannelCount>, style: CountStyle) -> Result<String, String> {
    let result = apply_counts(&app, &counts, style);
    *app.state::<Spike>().last_counts.lock().unwrap() = (counts, style);
    match &result {
        Ok(s) => log(&app, format!("tray counts: {s}")),
        Err(e) => log(&app, format!("tray counts failed: {e}")),
    }
    result
}

#[tauri::command]
fn set_shortcut(app: AppHandle, accelerator: String) -> Result<String, String> {
    let gs = app.global_shortcut();
    let spike = app.state::<Spike>();
    let mut current = spike.shortcut.lock().unwrap();
    if let Some(old) = current.take() {
        let _ = gs.unregister(old.as_str());
    }
    let accelerator = accelerator.trim().to_string();
    if accelerator.is_empty() {
        log(&app, "shortcut cleared");
        return Ok("(none)".into());
    }
    match gs.register(accelerator.as_str()) {
        Ok(()) => {
            log(&app, format!("shortcut registered: {accelerator}"));
            *current = Some(accelerator.clone());
            Ok(accelerator)
        }
        Err(e) => {
            log(&app, format!("shortcut {accelerator} failed: {e}"));
            Err(e.to_string())
        }
    }
}

#[tauri::command]
async fn notify(app: AppHandle, via: String, title: String, body: String, url: String) -> Result<(), String> {
    log(&app, format!("notify via {via}: {title}"));
    match via.as_str() {
        "plugin" => app
            .notification()
            .builder()
            .title(&title)
            .body(&body)
            .extra("url", &url)
            .show()
            .map_err(|e| e.to_string()),
        "user-notify" => {
            let manager = app.state::<Spike>().user_notify.clone();
            let builder = user_notify::NotificationBuilder::new()
                .title(&title)
                .body(&body)
                .set_user_info(HashMap::from([("url".to_string(), url)]));
            manager
                .send_notification(builder)
                .await
                .map(|_| ())
                .map_err(|e| format!("{e:?}"))
        }
        other => Err(format!("unknown variant {other}")),
    }
    .inspect(|()| log(&app, format!("notify via {via}: sent")))
    .inspect_err(|e| log(&app, format!("notify via {via} failed: {e}")))
}

/// Patrol reads its token from `gh auth token`. GUI apps on macOS do not inherit the shell PATH,
/// so Homebrew's directories are appended; on Windows `gh.exe` resolves through PATH.
#[tauri::command]
async fn gh_token(app: AppHandle, host: String) -> Result<String, String> {
    let mut cmd = std::process::Command::new("gh");
    cmd.args(["auth", "token", "--hostname", &host]);
    #[cfg(target_os = "macos")]
    {
        let path = std::env::var("PATH").unwrap_or_default();
        cmd.env("PATH", format!("{path}:/opt/homebrew/bin:/usr/local/bin"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let result = match cmd.output() {
        Err(e) => Err(format!("gh not found: {e}")),
        Ok(out) if !out.status.success() => Err(format!(
            "gh found, exit {}: {}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Ok(out) => {
            let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let kind = ["github_pat_", "gho_", "ghp_", "ghu_", "ghs_"]
                .into_iter()
                .find(|p| token.starts_with(p))
                .unwrap_or("unrecognised format");
            Ok(format!("ok: {} chars, {kind}", token.len()))
        }
    };
    log(&app, format!("gh auth token --hostname {host}: {}", match &result {
        Ok(s) => s.clone(),
        Err(e) => e.clone(),
    }));
    result
}

#[tauri::command]
fn settings(app: AppHandle) -> Settings {
    app.state::<Spike>().settings.lock().unwrap().clone()
}

#[tauri::command]
fn set_mac_panel(app: AppHandle, mode: MacPanel) -> Result<(), String> {
    let mut s = app.state::<Spike>().settings.lock().unwrap().clone();
    s.mac_panel = mode;
    let path = settings_path(&app).ok_or("no config dir")?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&path, serde_json::to_vec_pretty(&s).unwrap()).map_err(|e| e.to_string())?;
    log(&app, format!("mac panel mode -> {mode:?}, restarting"));
    app.restart();
}

/// The UI's data: the JSON file at PATROL_SPIKE_FIXTURE (a private export of the real app's defaults, see
/// scripts/export-fixture.sh), otherwise the synthetic demo data compiled into the binary.
#[tauri::command]
fn fixture(app: AppHandle) -> Result<serde_json::Value, String> {
    const DEMO: &str = include_str!("../../ui/demo-fixture.json");
    let text = match std::env::var("PATROL_SPIKE_FIXTURE") {
        Ok(path) if !path.is_empty() => {
            log(&app, format!("fixture: {path}"));
            std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?
        }
        _ => {
            log(&app, "fixture: embedded demo");
            DEMO.to_string()
        }
    };
    let mut value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("fixture is not valid JSON: {e}"))?;
    // Same keys as the page's URL query (channel, expand, tab), for scripted screenshots.
    if let (Ok(params), Some(obj)) = (std::env::var("PATROL_SPIKE_PARAMS"), value.as_object_mut()) {
        obj.insert("_params".into(), params.into());
    }
    Ok(value)
}

/// The page sizes the window to its content. The window is transparent and has no frame, so this is the
/// panel's size. While visible it keeps the top edge and re-centres horizontally on the monitor it is on,
/// the same rule `place_on_cursor_monitor` applies when showing.
#[tauri::command]
fn resize_panel(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    let win = app.get_webview_window(PANEL).ok_or("no panel")?;
    win.set_size(tauri::LogicalSize::new(width, height)).map_err(|e| e.to_string())?;
    if panel_visible(&app) {
        if let (Ok(Some(m)), Ok(pos), Ok(size)) = (win.current_monitor(), win.outer_position(), win.outer_size()) {
            let wa = *m.work_area();
            let x = wa.position.x + (wa.size.width as i32 - size.width as i32) / 2;
            win.set_position(PhysicalPosition::new(x, pos.y)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The page renders Patrol's menu bar label (MenuBarLabel.render) to a 2x PNG, 18pt high; it becomes
/// the tray's template icon.
#[tauri::command]
fn set_tray_label(
    app: AppHandle,
    png: Vec<u8>,
    width_pt: f64,
    hits: Vec<SegmentHit>,
    selected: Option<String>,
) -> Result<(), String> {
    let tray = app.tray_by_id(TRAY).ok_or("no tray")?;
    #[cfg(target_os = "macos")]
    mac::set_status_item_image(&app, png, width_pt, 18.0)?;
    #[cfg(not(target_os = "macos"))]
    {
        let image = tauri::image::Image::from_bytes(&png).map_err(|e| e.to_string())?;
        tray.set_icon(Some(image)).map_err(|e| e.to_string())?;
    }
    // After the image: tray-icon tracks clicks with a view over the button and resizes it to the button
    // only in its own setters. set_title is one of them, so the wider label stays clickable.
    tray.set_title(None::<&str>).map_err(|e| e.to_string())?;
    log(&app, format!("tray label: {width_pt:.1}pt wide, {} channel segments", hits.len()));
    #[cfg(target_os = "macos")]
    log(&app, format!("tray label: {}", mac::status_item_frames(&app)));
    let state = app.state::<Spike>();
    let mut label = state.tray_label.lock().unwrap();
    label.width_pt = width_pt;
    label.hits = hits;
    if selected.is_some() {
        label.selected = selected;
    }
    Ok(())
}

#[tauri::command]
fn set_selected_channel(app: AppHandle, id: String) {
    app.state::<Spike>().tray_label.lock().unwrap().selected = Some(id);
}

/// AppController.statusItemClicked: a click on a channel's segment selects that channel. If the panel is
/// open and the channel changed, it only switches the channel; otherwise it toggles the panel.
fn on_tray_left_click(app: &AppHandle, position: PhysicalPosition<f64>, rect: tauri::Rect) {
    let scale = app
        .monitor_from_point(position.x, position.y)
        .ok()
        .flatten()
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);
    let origin = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    let state = app.state::<Spike>();
    let (clicked, previous) = {
        let mut label = state.tray_label.lock().unwrap();
        // The image is centred in the button.
        let x = (position.x - origin.x) / scale - (size.width / scale - label.width_pt) / 2.0;
        let clicked = label.hits.iter().find(|h| h.start <= x && x < h.end).map(|h| h.channel_id.clone());
        let previous = label.selected.clone();
        if clicked.is_some() {
            label.selected = clicked.clone();
        }
        (clicked, previous)
    };
    if let Some(id) = &clicked {
        let _ = app.emit("select-channel", id);
    }
    if panel_visible(app) && clicked.is_some() && clicked != previous {
        log(app, format!("tray: switched to channel {}", clicked.unwrap_or_default()));
        return;
    }
    toggle(app, "tray");
}

/// Lets the page write to the same log as the Rust side (stderr, PATROL_SPIKE_LOG, the lab drawer).
#[tauri::command]
fn ui_log(app: AppHandle, msg: String) {
    log(&app, format!("ui: {msg}"));
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- self-test (CI)

/// With PATROL_SPIKE_SELFTEST=1 the app drives itself through the checks and exits, so CI on
/// macOS and Windows can show the log and a screenshot of the real OS.
fn selftest(app: AppHandle) {
    let secs = |s: u64| Duration::from_secs(s);
    let main = |app: &AppHandle, f: Box<dyn FnOnce(&AppHandle) + Send>| {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || f(&h));
    };
    std::thread::spawn(move || {
        std::thread::sleep(secs(2));
        log(&app, format!("selftest: os={} arch={}", std::env::consts::OS, std::env::consts::ARCH));
        if let Ok(monitors) = app.available_monitors() {
            for m in monitors {
                let wa = m.work_area();
                log(&app, format!(
                    "selftest: monitor {} pos=({}, {}) size={}x{} scale={:.2} work=({}, {}, {}x{})",
                    m.name().cloned().unwrap_or_default(), m.position().x, m.position().y,
                    m.size().width, m.size().height, m.scale_factor(),
                    wa.position.x, wa.position.y, wa.size.width, wa.size.height));
            }
        }
        main(&app, Box::new(|h| toggle(h, "selftest")));
        std::thread::sleep(secs(1));
        main(&app, Box::new(|h| {
            log(h, format!("selftest: panel visible = {}", panel_visible(h)));
            let counts = vec![
                ChannelCount { name: "デフォルト".into(), glyph: "◆".into(), count: 3 },
                ChannelCount { name: "レビュー".into(), glyph: "●".into(), count: 12 },
            ];
            let style = if cfg!(windows) { CountStyle::Badge } else { CountStyle::Title };
            let _ = set_counts(h.clone(), counts, style);
        }));
        // user-notify's send never resolves on Linux (observed), so fire both and move on.
        for via in ["plugin", "user-notify"] {
            tauri::async_runtime::spawn(notify(
                app.clone(),
                via.into(),
                format!("Patrol spike ({via})"),
                "CI が失敗しました: example/repo#123".into(),
                "https://github.com/tokibi/patrol".into(),
            ));
        }
        std::thread::sleep(secs(2));
        let _ = tauri::async_runtime::block_on(gh_token(app.clone(), "github.com".into()));
        let hold = std::env::var("PATROL_SPIKE_HOLD_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(15);
        log(&app, format!("selftest: holding {hold}s for screenshots"));
        std::thread::sleep(secs(hold));
        main(&app, Box::new(|h| toggle(h, "selftest")));
        std::thread::sleep(secs(1));
        log(&app, "selftest: done");
        app.exit(0);
    });
}

// ---------------------------------------------------------------- main

fn main() {
    STARTED.get_or_init(Instant::now);
    if let Ok(path) = std::env::var("PATROL_SPIKE_LOG") {
        if let Ok(f) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = LOG_FILE.set(Mutex::new(f));
        }
    }

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        log(app, format!("shortcut pressed: {shortcut}"));
                        toggle(app, "shortcut");
                    }
                })
                .build(),
        );
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .invoke_handler(tauri::generate_handler![
            platform, hide, set_counts, set_shortcut, notify, gh_token, settings, set_mac_panel, open_url, fixture,
            resize_panel, ui_log, set_tray_label, set_selected_channel
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let user_notify = user_notify::get_notification_manager(app.config().identifier.clone(), None);
            {
                let h = handle.clone();
                let registered = user_notify.register(
                    Box::new(move |response| {
                        log(&h, format!("user-notify response: {:?}", response.action));
                        if let (user_notify::NotificationResponseAction::Default, Some(url)) =
                            (&response.action, response.user_info.get("url"))
                        {
                            let _ = h.opener().open_url(url, None::<&str>);
                            log(&h, format!("opened {url}"));
                        }
                    }),
                    vec![],
                );
                log(&handle, format!("user-notify manager: {user_notify:?} register={registered:?}"));
            }
            {
                let m = user_notify.clone();
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let r = m.first_time_ask_for_notification_permission().await;
                    log(&h, format!("user-notify permission: {r:?}"));
                });
            }

            let settings = load_settings(&handle);
            app.manage(Spike {
                tray_label: Mutex::new(TrayLabel::default()),
                blur_hidden_at: Mutex::new(None),
                shortcut: Mutex::new(None),
                settings: Mutex::new(settings.clone()),
                last_counts: Mutex::new((vec![], CountStyle::default())),
                user_notify,
            });

            {
                let h = handle.clone();
                app.notification().on_action(move |action| {
                    let url = action
                        .notification()
                        .and_then(|n| n.extra().get("url"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    log(&h, format!("plugin notification action: {} url={url:?}", action.action_id()));
                    if let Some(url) = url {
                        let _ = h.opener().open_url(url, None::<&str>);
                    }
                })?;
            }

            let menu = Menu::with_items(
                app,
                &[
                    &MenuItem::with_id(app, "toggle", "パネルを表示/隠す", true, None::<&str>)?,
                    &MenuItem::with_id(app, "sync", "今すぐ同期", true, None::<&str>)?,
                    &PredefinedMenuItem::separator(app)?,
                    &MenuItem::with_id(app, "quit", "終了", true, None::<&str>)?,
                ],
            )?;
            TrayIconBuilder::with_id(TRAY)
                .icon_templated(badge::tray_icon(None))
                .tooltip("Patrol spike")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle(app, "menu"),
                    "sync" => log(app, "menu: 今すぐ同期"),
                    "quit" => app.exit(0),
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
                        on_tray_left_click(tray.app_handle(), position, rect);
                    }
                })
                .build(app)?;

            #[cfg(target_os = "macos")]
            if settings.mac_panel == MacPanel::Nspanel {
                mac::convert(&handle)?;
                log(&handle, "panel converted to NSPanel (nonactivating, all spaces, fullscreen auxiliary)");
            }

            let _ = set_shortcut(handle.clone(), DEFAULT_SHORTCUT.into());
            log(&handle, format!("ready: os={} mac_panel={:?}", std::env::consts::OS, settings.mac_panel));

            if std::env::var("PATROL_SPIKE_SELFTEST").is_ok() {
                selftest(handle.clone());
            }
            // Opens the panel once after launch, so a script can screenshot it without sending keystrokes.
            if std::env::var("PATROL_SPIKE_OPEN").is_ok() {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(1500));
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || toggle(&h2, "PATROL_SPIKE_OPEN"));
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != PANEL {
                return;
            }
            match event {
                WindowEvent::Focused(focused) => {
                    let app = window.app_handle();
                    log(app, format!("window focused={focused}"));
                    if !focused {
                        on_blur(app);
                    }
                }
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    hide_panel(window.app_handle(), "close requested");
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

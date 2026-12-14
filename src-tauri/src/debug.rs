//! Launch-time hooks for debug builds only. They take screenshots without any clicking.
//! - `PATROL_OPEN_ON_LAUNCH=1`: open the panel (or bring the standard window to the front in the standard style) about 1.5 seconds after launch
//! - `PATROL_DISPATCH_ON_LAUNCH=<channelId>`: dispatch `SelectChannel` once about 3 seconds after launch (to check that the UI redraws on a `state` event)
//! - `PATROL_REFRESH_ON_LAUNCH=<seconds>`: dispatch `RefreshNow` once after the given number of seconds (to check that a second tick runs after the first one without waiting for the interval)
//! - `PATROL_NOTIFY_ON_LAUNCH=<url>`: show one notification that opens `<url>` about 3 seconds after launch (to check that a click opens the URL)
//! - `PATROL_ACTION_FILE=<path>`: after launch, each time this file appears, read the JSON in it (one `Action`), delete the file, then dispatch the action. Use it to drive the effects of settings (login item, shortcut, settings file dialog) from outside, one after another.
//!   A key sent with `CGEvent` does not reach a hotkey unless the modifier key is also sent as a separate event. While the app is inactive, keys do not reach the panel, so click inside the dialog first.
//!   Launch with `HOME` set to a scratch directory so that the run does not touch development data.
//! - `PATROL_PROBE_COMMAND=<name>`: at launch, print the PATH this app inherited and the result of running `<name> --version` through `ProcessCommandRunner` (which passes the login shell's PATH)
use std::sync::Arc;
use std::time::Duration;

use patrol_core::auth::CommandRunner as _;
use patrol_core::ids::ChannelId;
use patrol_core::notifier::{NotificationContent, NotificationTitle};
use patrol_core::{Action, DialogView, ScreenView, SettingsYamlView, ViewState};
use tauri::{AppHandle, Manager};

use crate::command_runner::ProcessCommandRunner;
use crate::login_path::LoginPath;
use crate::notification::NotificationPresenter;
use crate::{display, ipc};

pub fn run_launch_hooks(app: &AppHandle) {
    if std::env::var("PATROL_OPEN_ON_LAUNCH").is_ok_and(|v| v == "1") {
        after(app, 1500, |app| display::open(app, "PATROL_OPEN_ON_LAUNCH"));
    }
    if let Some(seconds) = std::env::var("PATROL_REFRESH_ON_LAUNCH")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        after(app, seconds * 1000, |app| {
            eprintln!("[patrol] PATROL_REFRESH_ON_LAUNCH: RefreshNow");
            if let Err(e) = ipc::apply(app, Action::RefreshNow) {
                eprintln!("[patrol] dispatch に失敗: {e}");
            }
        });
    }
    if let Ok(url) = std::env::var("PATROL_NOTIFY_ON_LAUNCH") {
        let presenter = app.state::<NotificationPresenter>().inner().clone();
        let locale = app.state::<crate::CoreState>().0.lock().unwrap().locale();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let content = NotificationContent {
                title: NotificationTitle::NewMatch {
                    channel: "Default".to_owned(),
                },
                body: "owner/repo #1 通知の確認".to_owned(),
                url: url::Url::parse(&url).ok(),
            };
            eprintln!("[patrol] PATROL_NOTIFY_ON_LAUNCH: 通知を出す");
            presenter.present(&content, locale).await;
        });
    }
    if let Ok(command) = std::env::var("PATROL_PROBE_COMMAND") {
        let runner = ProcessCommandRunner::new(app.state::<Arc<LoginPath>>().inner().clone());
        tauri::async_runtime::spawn(async move {
            let path = std::env::var("PATH").unwrap_or_default();
            let result = runner.run(&command, &["--version"]).await;
            eprintln!("[patrol] PATROL_PROBE_COMMAND: PATH={path}");
            eprintln!("[patrol] PATROL_PROBE_COMMAND: {command} --version -> {result:?}");
        });
    }
    if let Ok(path) = std::env::var("PATROL_ACTION_FILE") {
        watch_action_file(app, path.into());
    }
    if let Ok(text) = std::env::var("PATROL_DISPATCH_ON_LAUNCH") {
        let Some(channel_id) = ChannelId::parse(&text) else {
            eprintln!("[patrol] PATROL_DISPATCH_ON_LAUNCH がチャンネルのIDではない: {text}");
            return;
        };
        after(app, 3000, move |app| {
            eprintln!("[patrol] PATROL_DISPATCH_ON_LAUNCH: SelectChannel {channel_id}");
            if let Err(e) = ipc::apply(app, Action::SelectChannel { channel_id }) {
                eprintln!("[patrol] dispatch に失敗: {e}");
            }
        });
    }
}

/// Waits, then runs on the main thread
fn after(app: &AppHandle, millis: u64, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(millis));
        let h = app.clone();
        let _ = app.run_on_main_thread(move || f(&h));
    });
}

/// A summary of the settings and the dialog, added to the state log
pub fn describe(view: &ViewState) -> String {
    let settings = match &view.screen {
        ScreenView::Settings { settings } => format!(
            "settings(windowStyle={:?}, launchAtLogin={}, shortcut={:?}, recording={}, yaml={})",
            settings.window_style,
            settings.launch_at_login,
            settings.shortcut.as_ref().map(|s| s.keys.join("")),
            settings.recording_shortcut,
            match settings.yaml {
                SettingsYamlView::Current { .. } => "current",
                SettingsYamlView::Edited { .. } => "edited",
                SettingsYamlView::Unavailable { .. } => "unavailable",
            }
        ),
        ScreenView::Main { .. } => "main".to_owned(),
    };
    let dialog = match &view.dialog {
        None => "none".to_owned(),
        Some(DialogView::ImportConfirm(c)) => format!(
            "importConfirm(channels={}, queries={}, addedHosts={:?})",
            c.channel_count, c.query_count, c.added_hostnames
        ),
        Some(DialogView::Notice { notice: n }) => format!("notice({n:?})"),
        Some(DialogView::QueryEditor(_)) => "queryEditor".to_owned(),
        Some(DialogView::ChannelEditor(_)) => "channelEditor".to_owned(),
    };
    format!("screen={settings} dialog={dialog}")
}

/// When the file appears, dispatches the `Action` JSON inside it and deletes the file
fn watch_action_file(app: &AppHandle, path: std::path::PathBuf) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(200));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let _ = std::fs::remove_file(&path);
        match serde_json::from_str::<Action>(&text) {
            Ok(action) => {
                eprintln!("[patrol] PATROL_ACTION_FILE: {action:?}");
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if let Err(e) = ipc::apply(&handle, action) {
                        eprintln!("[patrol] dispatch に失敗: {e}");
                    }
                });
            }
            Err(e) => eprintln!("[patrol] PATROL_ACTION_FILE の中身を読めない: {e}"),
        }
    });
}

//! デバッグビルドだけの起動時フック。スクリーンショットを、クリックなしで撮るために使う。
//! - `PATROL_OPEN_ON_LAUNCH=1`: 起動の約1.5秒後にパネルを開く
//! - `PATROL_DISPATCH_ON_LAUNCH=<channelId>`: 起動の約3秒後に `SelectChannel` を1回 dispatch する(UIが `state` イベントを受けて描画し直すことの確認用)
//! - `PATROL_REFRESH_ON_LAUNCH=<秒>`: 起動の指定秒後に `RefreshNow` を1回 dispatch する(初回のtickの後に、間隔を待たず2回目のtickが走ることの確認用)
//! - `PATROL_NOTIFY_ON_LAUNCH=<url>`: 起動の約3秒後に、`<url>` を開く通知を1件出す(クリックでURLが開くことの確認用)
//! - `PATROL_PROBE_COMMAND=<name>`: 起動時に、このアプリが継承したPATHと、`ProcessCommandRunner`(ログインシェルのPATHを渡す)で `<name> --version` を実行した結果を出す
use std::sync::Arc;
use std::time::Duration;

use patrol_core::auth::CommandRunner as _;
use patrol_core::ids::ChannelId;
use patrol_core::notifier::NotificationContent;
use patrol_core::Action;
use tauri::{AppHandle, Manager};

use crate::command_runner::ProcessCommandRunner;
use crate::login_path::LoginPath;
use crate::notification::NotificationPresenter;
use crate::{ipc, panel};

pub fn run_launch_hooks(app: &AppHandle) {
    if std::env::var("PATROL_OPEN_ON_LAUNCH").is_ok_and(|v| v == "1") {
        after(app, 1500, |app| panel::toggle(app, "PATROL_OPEN_ON_LAUNCH"));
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
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let content = NotificationContent {
                title: "デフォルトに追加".to_owned(),
                body: "owner/repo #1 通知の確認".to_owned(),
                url: url::Url::parse(&url).ok(),
            };
            eprintln!("[patrol] PATROL_NOTIFY_ON_LAUNCH: 通知を出す");
            presenter.present(&content).await;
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

/// 待ってからメインスレッドで実行する
fn after(app: &AppHandle, millis: u64, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(millis));
        let h = app.clone();
        let _ = app.run_on_main_thread(move || f(&h));
    });
}

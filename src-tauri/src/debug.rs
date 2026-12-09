//! デバッグビルドだけの起動時フック。スクリーンショットを、クリックなしで撮るために使う。
//! - `PATROL_OPEN_ON_LAUNCH=1`: 起動の約1.5秒後にパネルを開く
//! - `PATROL_DISPATCH_ON_LAUNCH=<channelId>`: 起動の約3秒後に `SelectChannel` を1回 dispatch する(UIが `state` イベントを受けて描画し直すことの確認用)
use std::time::Duration;

use patrol_core::Action;
use tauri::AppHandle;

use crate::{ipc, panel};

pub fn run_launch_hooks(app: &AppHandle) {
    if std::env::var("PATROL_OPEN_ON_LAUNCH").is_ok_and(|v| v == "1") {
        after(app, 1500, |app| panel::toggle(app, "PATROL_OPEN_ON_LAUNCH"));
    }
    if let Ok(channel_id) = std::env::var("PATROL_DISPATCH_ON_LAUNCH") {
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

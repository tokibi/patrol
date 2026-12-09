//! デバッグビルドだけの起動時フック。スクリーンショットを、クリックなしで撮るために使う。
//! - `PATROL_OPEN_ON_LAUNCH=1`: 起動の約1.5秒後にパネルを開く
//! - `PATROL_DISPATCH_ON_LAUNCH=<channelId>`: 起動の約3秒後に `SelectChannel` を1回 dispatch する(UIが `state` イベントを受けて描画し直すことの確認用)
//! - `PATROL_DEMO_LABEL=<spec>`: 起動の約0.5秒後に、メニューバーのラベルを `<spec>` で描く。
//!   `;` 区切りで、`ci` は警告アイコン、`<シンボル名>:<件数>` はセグメント(例: `ci;tray.full:3;eye:12`)。
//!   セグメントのチャンネルIDは `00000000-0000-0000-0000-00000000000N`(Nは1から順に)
//! - `PATROL_NOTIFY_ON_LAUNCH=<url>`: 起動の約3秒後に、`<url>` を開く通知を1件出す(クリックでURLが開くことの確認用)
//! - `PATROL_PROBE_COMMAND=<name>`: 起動時に、このアプリが見るPATHと、`ProcessCommandRunner` で `<name> --version` を実行した結果を出す
use std::time::Duration;

use patrol_core::auth::CommandRunner as _;
use patrol_core::ids::ChannelId;
use patrol_core::notifier::NotificationContent;
use patrol_core::Action;
use tauri::{AppHandle, Manager};

use crate::command_runner::ProcessCommandRunner;
use crate::menu_bar_label::{LabelSegment, LabelState};
use crate::notification::NotificationPresenter;
use crate::{ipc, panel, tray};

pub fn run_launch_hooks(app: &AppHandle) {
    if std::env::var("PATROL_OPEN_ON_LAUNCH").is_ok_and(|v| v == "1") {
        after(app, 1500, |app| panel::toggle(app, "PATROL_OPEN_ON_LAUNCH"));
    }
    if let Ok(spec) = std::env::var("PATROL_DEMO_LABEL") {
        after(app, 500, move |app| {
            tray::set_label(app, parse_demo_label(&spec));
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
        tauri::async_runtime::spawn(async move {
            let path = std::env::var("PATH").unwrap_or_default();
            let result = ProcessCommandRunner.run(&command, &["--version"]).await;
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

/// `ci;tray.full:3;eye:12` のような指定をラベルの内容にする。解釈できない部分は読み飛ばす
fn parse_demo_label(spec: &str) -> LabelState {
    let mut label = LabelState::default();
    for part in spec
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        if part == "ci" {
            label.has_ci_failure = true;
        } else if let Some((symbol, count)) = part.split_once(':') {
            let Ok(count) = count.parse() else { continue };
            label.segments.push(LabelSegment {
                channel_id: ChannelId::from_u128(label.segments.len() as u128 + 1),
                symbol: symbol.to_owned(),
                count,
            });
        }
    }
    label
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_label_reads_the_warning_and_the_segments_in_order() {
        let label = parse_demo_label("ci; tray.full:3 ;eye:12;;broken;x:y");

        assert!(label.has_ci_failure);
        assert_eq!(
            label.segments,
            vec![
                LabelSegment {
                    channel_id: ChannelId::from_u128(1),
                    symbol: "tray.full".to_owned(),
                    count: 3
                },
                LabelSegment {
                    channel_id: ChannelId::from_u128(2),
                    symbol: "eye".to_owned(),
                    count: 12
                },
            ]
        );
        assert!(parse_demo_label("").is_empty());
    }
}

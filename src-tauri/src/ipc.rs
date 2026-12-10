//! コアとUIの橋渡し。UIは `view_state` で初期状態を読み、`dispatch` で操作を渡す。
//! `dispatch` はコアを更新したあと、新しい `ViewState` をイベント `state` で流す。
use patrol_core::{Action, Effect, ViewStateUpdate};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::polling_loop::Refresher;
use crate::revision::Revisions;
use crate::{login_item, panel, settings_dialog, shortcut, tray, CoreState};

/// UIが購読するイベントの名前
pub const STATE_EVENT: &str = "state";

/// 初期状態の読み込み。イベント `state` と同じ版番号の列に属し、UIは新しいほうを残す
#[tauri::command]
pub fn view_state(core: State<'_, CoreState>, revisions: State<'_, Revisions>) -> ViewStateUpdate {
    let snapshot = revisions.snapshot(&core.0);
    ViewStateUpdate {
        revision: snapshot.revision,
        view: snapshot.view,
    }
}

/// URLの `open` の許可。UIと通知が開くのはGitHubのPR・issue・checkのURLだけなので、http(s)以外は開かない
pub(crate) fn is_openable(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| matches!(parsed.scheme(), "http" | "https"))
}

/// リンクをブラウザで開く(PR・issue・checkのタイトルやリポジトリのクリック)
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !is_openable(&url) {
        return Err(format!("開けないURL: {url}"));
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn dispatch(app: AppHandle, action: Action) -> Result<(), String> {
    apply(&app, action)
}

/// コアに操作を渡し、返ってきた処理を実行して、更新後の状態をUIとメニューバーへ流す。
/// IPCのコマンドとメニューバーのクリック、デバッグ用の処理が共有する
pub fn apply(app: &AppHandle, action: Action) -> Result<(), String> {
    // 設定を開くときは、OSのログイン項目の実際の状態を表示に反映する(Swift版の `SettingsView` の初期化)
    if matches!(action, Action::OpenSettings | Action::ToggleSettings) {
        sync_launch_at_login(app);
    }
    let effects = app.state::<CoreState>().0.lock().unwrap().dispatch(action);
    run_effects(app, effects);
    publish(app)
}

/// コアが返した処理をシェルで実行する。
/// `RefreshNow` はポーリングのループを起こして次のtickで全ホストを取得し直させる。
/// 設定ファイルのダイアログは、選んだ結果を別の `Action` としてコアへ返す
pub fn run_effects(app: &AppHandle, effects: Vec<Effect>) {
    for effect in effects {
        match effect {
            Effect::RefreshNow => app.state::<Refresher>().request(),
            Effect::SetLaunchAtLogin(enabled) => set_launch_at_login(app, enabled),
            Effect::RegisterShortcut(shortcut) => shortcut::register(app, shortcut),
            Effect::ExportSettings { text } => settings_dialog::export(app, text),
            Effect::ImportSettingsRequested => settings_dialog::import(app),
            Effect::ApplyLocale(locale) => tray::apply_locale(app, locale),
            Effect::Quit => app.exit(0),
        }
    }
}

/// ログイン項目を登録・解除する。失敗したら、実際の状態をコアへ報告して表示を戻す
fn set_launch_at_login(app: &AppHandle, enabled: bool) {
    match login_item::set(enabled) {
        Ok(()) => eprintln!("[patrol] ログイン項目を{}にした", on_off(enabled)),
        Err(e) => {
            eprintln!("[patrol] ログイン項目を{}にできない: {e}", on_off(enabled));
            sync_launch_at_login(app);
        }
    }
}

/// OSのログイン項目の実際の状態をコアへ報告する。コアの値と食い違っていれば、設定の表示がそちらに合う。
/// 起動時と設定を開くときに呼ぶ。状態の配信は呼び出し元の `publish` に任せる
pub fn sync_launch_at_login(app: &AppHandle) {
    let enabled = login_item::is_enabled();
    eprintln!("[patrol] ログイン項目の実際の状態: {}", on_off(enabled));
    let effects = app
        .state::<CoreState>()
        .0
        .lock()
        .unwrap()
        .dispatch(Action::SyncLaunchAtLogin { enabled });
    debug_assert!(effects.is_empty());
}

fn on_off(enabled: bool) -> &'static str {
    if enabled {
        "有効"
    } else {
        "無効"
    }
}

/// コアの現在の状態をUI(イベント `state`)、メニューバーのラベル、パネルの幅へ流す。
/// 選択の変更や取得の完了で、パネルの件数とラベルの両方が変わるため、3つは必ず一緒に更新する。
/// IPCのスレッド、トレイ、ポーリングのループから並行して呼ばれる。状態を切り出すときに版番号を付け、
/// 反映する側(UIのブリッジ、`tray::set_label`、`panel::fit_to_width`)が古い版を捨てる。ロックは持ち越さない
pub fn publish(app: &AppHandle) -> Result<(), String> {
    let snapshot = app
        .state::<Revisions>()
        .snapshot(&app.state::<CoreState>().0);
    tray::set_label(app, snapshot.revision, snapshot.menu_bar);
    panel::fit_to_width(app, snapshot.revision, snapshot.view.layout.panel_width);
    let update = ViewStateUpdate {
        revision: snapshot.revision,
        view: snapshot.view,
    };
    app.emit(STATE_EVENT, &update).map_err(|e| e.to_string())?;
    #[cfg(debug_assertions)]
    eprintln!(
        "[patrol] state emitted: revision={} selected={:?} {}",
        update.revision,
        update.view.sidebar.selected_channel_id,
        crate::debug::describe(&update.view)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_openable;

    #[test]
    fn opens_http_and_https() {
        assert!(is_openable("https://github.com/acme/widgets/pull/1"));
        assert!(is_openable("http://ghes.example.test/a"));
    }

    #[test]
    fn refuses_other_schemes_and_garbage() {
        assert!(!is_openable("file:///etc/passwd"));
        assert!(!is_openable("javascript:alert(1)"));
        assert!(!is_openable("x-apple.systempreferences:"));
        assert!(!is_openable("not a url"));
    }
}

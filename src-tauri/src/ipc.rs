//! コアとUIの橋渡し。UIは `view_state` で初期状態を読み、`dispatch` で操作を渡す。
//! `dispatch` はコアを更新したあと、新しい `ViewState` をイベント `state` で流す。
use patrol_core::{Action, Effect, ViewState};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::polling_loop::Refresher;
use crate::{tray, CoreState};

/// UIが購読するイベントの名前
pub const STATE_EVENT: &str = "state";

#[tauri::command]
pub fn view_state(core: State<'_, CoreState>) -> ViewState {
    core.0.lock().unwrap().view()
}

#[tauri::command]
pub fn dispatch(app: AppHandle, action: Action) -> Result<(), String> {
    apply(&app, action)
}

/// コアに操作を渡し、返ってきた処理を実行して、更新後の状態をUIとメニューバーへ流す。
/// IPCのコマンドとメニューバーのクリック、デバッグ用の処理が共有する
pub fn apply(app: &AppHandle, action: Action) -> Result<(), String> {
    let effects = app.state::<CoreState>().0.lock().unwrap().dispatch(action);
    run_effects(app, effects);
    publish(app)
}

/// コアが返した処理をシェルで実行する。
/// `RefreshNow` はポーリングのループを起こして次のtickで全ホストを取得し直させる。
/// ログイン項目・ショートカット・設定ファイルのダイアログはまだ実装していない
pub fn run_effects(app: &AppHandle, effects: Vec<Effect>) {
    for effect in effects {
        match effect {
            Effect::RefreshNow => app.state::<Refresher>().request(),
            other => eprintln!("[patrol] not yet implemented in the shell: {other:?}"),
        }
    }
}

/// コアの現在の状態をUI(イベント `state`)とメニューバーのラベルへ流す。
/// 選択の変更や取得の完了で、パネルの件数とラベルの両方が変わるため、2つは必ず一緒に更新する
pub fn publish(app: &AppHandle) -> Result<(), String> {
    let (view, menu_bar) = {
        let core = app.state::<CoreState>();
        let core = core.0.lock().unwrap();
        (core.view(), core.menu_bar())
    };
    tray::set_label(app, menu_bar);
    app.emit(STATE_EVENT, &view).map_err(|e| e.to_string())?;
    #[cfg(debug_assertions)]
    eprintln!(
        "[patrol] state emitted: selected={:?}",
        view.sidebar.selected_channel_id
    );
    Ok(())
}

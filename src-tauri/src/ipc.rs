//! コアとUIの橋渡し。UIは `view_state` で初期状態を読み、`dispatch` で操作を渡す。
//! `dispatch` はコアを更新したあと、新しい `ViewState` をイベント `state` で流す。
use patrol_core::{Action, ViewState};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::CoreState;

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

/// コアに操作を渡し、更新後の状態をUIへ流す。IPCのコマンドとデバッグ用の処理が共有する。
pub fn apply(app: &AppHandle, action: Action) -> Result<(), String> {
    let state = app.state::<CoreState>();
    let view = {
        let mut core = state.0.lock().unwrap();
        core.dispatch(action);
        core.view()
    };
    app.emit(STATE_EVENT, &view).map_err(|e| e.to_string())?;
    #[cfg(debug_assertions)]
    eprintln!(
        "[patrol] state emitted: selected={:?}",
        view.channels
            .iter()
            .find(|channel| channel.selected)
            .map(|channel| &channel.name)
    );
    Ok(())
}

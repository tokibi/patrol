//! パネルの表示と非表示。位置は「マウスのあるディスプレイの中央、上端は表示領域の1/4」(Swift版と同じ)。
#[cfg(target_os = "macos")]
mod nspanel;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::PANEL;

/// フォーカス喪失で隠した直後のトレイクリックは同じ操作の続きとして扱う。
/// トレイのアイコンを押した時点でフォーカスが外れてパネルが隠れ、離したときに開き直してはならない。
const BLUR_CLICK_GRACE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct PanelState {
    blur_hidden_at: Mutex<Option<Instant>>,
    /// `run_modal` の入れ子の深さ。0より大きい間はフォーカスを失ってもパネルを閉じない
    modal_depth: AtomicUsize,
}

#[cfg(target_os = "macos")]
pub fn convert_to_nspanel(app: &AppHandle) -> tauri::Result<()> {
    nspanel::convert(app)
}

pub fn is_visible(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    return nspanel::is_visible(app);
    #[cfg(not(target_os = "macos"))]
    return app
        .get_webview_window(PANEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
}

pub fn hide(app: &AppHandle, why: &str) {
    #[cfg(target_os = "macos")]
    nspanel::hide(app);
    #[cfg(not(target_os = "macos"))]
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.hide();
    }
    eprintln!("[patrol] hide ({why})");
}

pub fn show(app: &AppHandle, why: &str) {
    if let Err(e) = place(app) {
        eprintln!("[patrol] 位置を決められない: {e}");
    }
    #[cfg(target_os = "macos")]
    nspanel::show(app);
    #[cfg(not(target_os = "macos"))]
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.show();
        let _ = w.set_focus();
    }
    // 一度も表示していないウィンドウは、表示後でないと実際の大きさが分からない場合があるため、置き直す
    if let Err(e) = place(app) {
        eprintln!("[patrol] 位置を決められない: {e}");
    }
    eprintln!("[patrol] show ({why})");
}

pub fn toggle(app: &AppHandle, source: &str) {
    if is_visible(app) {
        hide(app, &format!("{source} toggle"));
        return;
    }
    if source == "tray" {
        let hidden_at = *app.state::<PanelState>().blur_hidden_at.lock().unwrap();
        if hidden_at.is_some_and(|t| t.elapsed() < BLUR_CLICK_GRACE) {
            eprintln!("[patrol] フォーカス喪失の直後のトレイクリックなので閉じたままにする");
            return;
        }
    }
    show(app, source);
}

pub fn on_blur(app: &AppHandle) {
    if app.state::<PanelState>().modal_depth.load(Ordering::SeqCst) > 0 {
        eprintln!("[patrol] モーダルの表示中なのでフォーカス喪失でも閉じない");
        return;
    }
    if !is_visible(app) {
        return;
    }
    *app.state::<PanelState>().blur_hidden_at.lock().unwrap() = Some(Instant::now());
    hide(app, "focus lost");
}

/// ファイル選択パネルのように、キーを奪うモーダルを表示している間、パネルを開いたままにする。
/// モーダルがキーを取ると `on_blur` が呼ばれ、操作の途中でパネルが閉じてしまうため。
/// アプリは非アクティブのことがあり、モーダルを前面に出すために先に有効化する。
/// モーダルが閉じたら、パネルが開いていればキーを戻す(Swift版の `runModal`)。メインスレッドで呼ぶ
pub fn run_modal<T>(app: &AppHandle, body: impl FnOnce() -> T) -> T {
    struct Depth<'a>(&'a AppHandle);
    impl Drop for Depth<'_> {
        fn drop(&mut self) {
            let depth = self.0.state::<PanelState>();
            if depth.modal_depth.fetch_sub(1, Ordering::SeqCst) == 1 && is_visible(self.0) {
                #[cfg(target_os = "macos")]
                nspanel::make_key(self.0);
            }
        }
    }
    app.state::<PanelState>()
        .modal_depth
        .fetch_add(1, Ordering::SeqCst);
    let _depth = Depth(app);
    #[cfg(target_os = "macos")]
    nspanel::activate_app();
    body()
}

/// マウスのあるディスプレイの中央に、上端を表示領域の1/4の高さで置く。座標は仮想デスクトップの物理ピクセル。
fn place(app: &AppHandle) -> Result<(), String> {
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
    let size = || -> Result<PhysicalSize<u32>, String> {
        let size = win.outer_size().map_err(|e| e.to_string())?;
        if size.width > 0 && size.height > 0 {
            return Ok(size);
        }
        // 実体化前は 0x0 を返すことがあるため、設定の大きさで代用する
        let c = &app.config().app.windows[0];
        Ok(tauri::LogicalSize::new(c.width, c.height).to_physical(monitor.scale_factor()))
    };
    let before = size()?;
    win.set_position(target(before))
        .map_err(|e| e.to_string())?;
    // 別の倍率のディスプレイへ動かすと大きさが変わることがあるため、動かした後の大きさで置き直す
    let after = size()?;
    if after != before {
        win.set_position(target(after)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

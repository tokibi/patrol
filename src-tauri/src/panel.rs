//! パネルの表示と非表示。位置は「マウスのあるディスプレイの中央、上端は表示領域の1/4」(Swift版と同じ)。
#[cfg(target_os = "macos")]
mod nspanel;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::PANEL;

/// パネルの高さ(pt)。Swift版の `Metrics.contentHeight`。幅だけがペイン幅に応じて変わる
const PANEL_HEIGHT: f64 = 600.0;

/// フォーカス喪失で隠した直後のトレイクリックは同じ操作の続きとして扱う。
/// トレイのアイコンを押した時点でフォーカスが外れてパネルが隠れ、離したときに開き直してはならない。
const BLUR_CLICK_GRACE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct PanelState {
    blur_hidden_at: Mutex<Option<Instant>>,
    /// `run_modal` の入れ子の深さ。0より大きい間はフォーカスを失ってもパネルを閉じない
    modal_depth: AtomicUsize,
    /// 最後に反映したパネルの幅(pt)。変わっていなければウィンドウに触らない
    fitted_width: Mutex<Option<f64>>,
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

/// コアが公開したパネルの幅にウィンドウを合わせる。ペイン幅のドラッグやアクティビティの開閉で幅が変わるたびに、
/// `ipc::publish` から呼ばれる。幅は切り上げて整数ptにする(Swift版の `integral`)。
/// 表示中は、上端の位置を保ったまま、いるディスプレイの横中央に置き直す
pub fn fit_to_width(app: &AppHandle, panel_width: f64) {
    let width = panel_width.ceil();
    {
        let state = app.state::<PanelState>();
        let mut fitted = state.fitted_width.lock().unwrap();
        if *fitted == Some(width) {
            return;
        }
        *fitted = Some(width);
    }
    let Some(win) = app.get_webview_window(PANEL) else {
        return;
    };
    if let Err(e) = win.set_size(tauri::LogicalSize::new(width, PANEL_HEIGHT)) {
        eprintln!("[patrol] パネルの大きさを変えられない: {e}");
        return;
    }
    // 非表示のパネルは、次に表示するときの `place` が置く
    if !is_visible(app) {
        return;
    }
    if let Err(e) = recenter_keeping_top(&win) {
        eprintln!("[patrol] パネルを置き直せない: {e}");
    }
}

/// 上端のy座標を保ち、いるディスプレイの表示領域の横中央に置き直す
fn recenter_keeping_top(win: &tauri::WebviewWindow) -> Result<(), String> {
    let monitor = win
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("no monitor")?;
    let top = win.outer_position().map_err(|e| e.to_string())?.y;
    let size = win.outer_size().map_err(|e| e.to_string())?;
    let work_area = *monitor.work_area();
    let x = centered_x(work_area.position.x, work_area.size.width, size.width);
    win.set_position(PhysicalPosition::new(x, top))
        .map_err(|e| e.to_string())
}

/// 表示領域の横中央に置いたときの、左端のx座標
fn centered_x(area_x: i32, area_width: u32, width: u32) -> i32 {
    area_x + (area_width as i32 - width as i32) / 2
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
            centered_x(wa.position.x, wa.size.width, size.width),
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

#[cfg(test)]
mod tests {
    use super::centered_x;

    #[test]
    fn centered_x_puts_the_panel_in_the_middle_of_the_work_area() {
        assert_eq!(centered_x(0, 2000, 1000), 500);
    }

    #[test]
    fn centered_x_follows_a_display_that_is_not_at_the_origin() {
        assert_eq!(centered_x(-1920, 1920, 1000), -1460);
    }

    #[test]
    fn centered_x_may_be_left_of_the_work_area_when_the_panel_is_wider() {
        assert_eq!(centered_x(0, 800, 1000), -100);
    }
}

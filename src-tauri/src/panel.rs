//! パネルの表示と非表示。位置は「マウスのあるディスプレイの中央、上端は表示領域の1/4」(Swift版と同じ)。
#[cfg(target_os = "macos")]
mod nspanel;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::revision::LatestRevision;
use crate::PANEL;

/// パネルの高さ(pt)。Swift版の `Metrics.contentHeight`。幅だけがペイン幅に応じて変わる
const PANEL_HEIGHT: f64 = 600.0;

/// フォーカス喪失で隠した直後のトレイクリックは同じ操作の続きとして扱う。
/// トレイのアイコンを押した時点でフォーカスが外れてパネルが隠れ、離したときに開き直してはならない。
const BLUR_CLICK_GRACE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct PanelState {
    /// パネルが表示中か。AppKitのウィンドウの状態はメインスレッドからしか読めないため、
    /// 表示と非表示を行うこのモジュールの関数(`show` / `hide`)が更新し、どのスレッドからでも読む。
    /// ほかの経路で隠れないよう、`nspanel::convert` でフォーカスを失っても自動では隠れない設定にしている
    visible: AtomicBool,
    blur_hidden_at: Mutex<Option<Instant>>,
    /// `run_modal` の入れ子の深さ。0より大きい間はフォーカスを失ってもパネルを閉じない
    modal_depth: AtomicUsize,
    /// 最後に反映したパネルの幅(pt)。変わっていなければウィンドウに触らない
    fitted_width: Mutex<Option<f64>>,
    /// 最後に幅へ反映した版。メインスレッドの上で確認し、古い版の幅でウィンドウを戻さない
    applied_revision: LatestRevision,
}

#[cfg(target_os = "macos")]
pub fn convert_to_nspanel(app: &AppHandle) -> tauri::Result<()> {
    nspanel::convert(app)
}

/// パネルが表示中か。どのスレッドからでも呼べる(`PanelState::visible`)
pub fn is_visible(app: &AppHandle) -> bool {
    app.state::<PanelState>().visible.load(Ordering::SeqCst)
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(
        clippy::disallowed_methods,
        reason = "On other platforms than macOS this hides the Tauri window directly. Only this function may hide the panel"
    )
)]
pub fn hide(app: &AppHandle, why: &str) {
    #[cfg(target_os = "macos")]
    nspanel::hide(app);
    #[cfg(not(target_os = "macos"))]
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.hide();
    }
    app.state::<PanelState>()
        .visible
        .store(false, Ordering::SeqCst);
    eprintln!("[patrol] hide ({why})");
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(
        clippy::disallowed_methods,
        reason = "On other platforms than macOS this shows the Tauri window directly. Only this function may show the panel"
    )
)]
pub fn show(app: &AppHandle, why: &str) {
    if let Err(e) = place(app) {
        eprintln!("[patrol] 位置を決められない: {e}");
    }
    #[cfg(target_os = "macos")]
    let shown = nspanel::show(app);
    #[cfg(not(target_os = "macos"))]
    let shown = app.get_webview_window(PANEL).is_some_and(|w| {
        let shown = w.show().is_ok();
        let _ = w.set_focus();
        shown
    });
    app.state::<PanelState>()
        .visible
        .store(shown, Ordering::SeqCst);
    // 一度も表示していないウィンドウは、表示後でないと実際の大きさが分からない場合があるため、置き直す
    if let Err(e) = place(app) {
        eprintln!("[patrol] 位置を決められない: {e}");
    }
    eprintln!("[patrol] show ({why})");
}

/// `toggle` がすること
#[derive(Debug, PartialEq, Eq)]
enum Toggle {
    Hide,
    Show,
    /// フォーカス喪失の直後のトレイクリックなので、閉じたままにする
    StayClosed,
}

/// 表示中なら隠す。隠れていれば開く。ただしトレイの押下でフォーカスを失って隠れた直後は、同じ操作の続きとして開かない
fn decide_toggle(visible: bool, source: &str, blur_hidden_for: Option<Duration>) -> Toggle {
    if visible {
        return Toggle::Hide;
    }
    if source == "tray" && blur_hidden_for.is_some_and(|elapsed| elapsed < BLUR_CLICK_GRACE) {
        return Toggle::StayClosed;
    }
    Toggle::Show
}

pub fn toggle(app: &AppHandle, source: &str) {
    let state = app.state::<PanelState>();
    let blur_hidden_for = state.blur_hidden_at.lock().unwrap().map(|t| t.elapsed());
    match decide_toggle(is_visible(app), source, blur_hidden_for) {
        Toggle::Hide => hide(app, &format!("{source} toggle")),
        Toggle::Show => show(app, source),
        Toggle::StayClosed => {
            eprintln!("[patrol] フォーカス喪失の直後のトレイクリックなので閉じたままにする");
        }
    }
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
/// `ipc::publish` から呼ばれる。どのスレッドからでも呼べ、メインスレッドの完了は待たない。
/// 反映はメインスレッドへ渡して行い、`revision`(`Revisions::snapshot` が付けた版)の確認もそこで行う。
/// 反映の順がメインスレッドで決まり、古い版の幅が新しい版の幅を上書きしない
pub fn fit_to_width(app: &AppHandle, revision: u64, panel_width: f64) {
    let on_main = app.clone();
    if let Err(e) =
        app.run_on_main_thread(move || fit_on_main_thread(&on_main, revision, panel_width))
    {
        eprintln!("[patrol] パネルの大きさをメインスレッドへ渡せない: {e}");
    }
}

/// `fit_to_width` の本体。幅は切り上げて整数ptにする(Swift版の `integral`)。
/// 表示中は、上端の位置を保ったまま、いるディスプレイの横中央に置き直す
fn fit_on_main_thread(app: &AppHandle, revision: u64, panel_width: f64) {
    if !app.state::<PanelState>().applied_revision.admit(revision) {
        return;
    }
    let width = panel_width.ceil();
    let resized = resize_if_changed(&app.state::<PanelState>().fitted_width, width, || {
        let win = app.get_webview_window(PANEL).ok_or("no panel")?;
        win.set_size(tauri::LogicalSize::new(width, PANEL_HEIGHT))
            .map_err(|e| e.to_string())
    });
    match resized {
        Ok(false) => return,
        Ok(true) => {}
        Err(e) => {
            eprintln!("[patrol] パネルの大きさを変えられない: {e}");
            return;
        }
    }
    let Some(win) = app.get_webview_window(PANEL) else {
        return;
    };
    // 非表示のパネルは、次に表示するときの `place` が置く
    if !is_visible(app) {
        return;
    }
    if let Err(e) = recenter_keeping_top(&win) {
        eprintln!("[patrol] パネルを置き直せない: {e}");
    }
}

/// `width` が最後に反映した幅と違うときだけ `resize` を呼び、成功したときにだけ幅を覚える。
/// 失敗した幅を覚えると、同じ幅での次の呼び出しが何もせず、ウィンドウが違う幅のまま残るため。
/// `resize` はメインスレッドの完了を待つことがあるので、ロックは持ったまま呼ばない。
/// 戻り値は、ウィンドウの大きさを変えたかどうか
fn resize_if_changed(
    fitted: &Mutex<Option<f64>>,
    width: f64,
    resize: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    if *fitted.lock().unwrap() == Some(width) {
        return Ok(false);
    }
    resize()?;
    *fitted.lock().unwrap() = Some(width);
    Ok(true)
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
    use std::cell::Cell;
    use std::sync::Mutex;
    use std::time::Duration;

    use super::{centered_x, decide_toggle, resize_if_changed, Toggle, BLUR_CLICK_GRACE};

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

    #[test]
    fn toggling_a_visible_panel_hides_it_whatever_the_source() {
        assert_eq!(decide_toggle(true, "tray", None), Toggle::Hide);
        assert_eq!(decide_toggle(true, "shortcut", None), Toggle::Hide);
    }

    #[test]
    fn toggling_a_hidden_panel_shows_it() {
        assert_eq!(decide_toggle(false, "tray", None), Toggle::Show);
        assert_eq!(decide_toggle(false, "shortcut", None), Toggle::Show);
    }

    #[test]
    fn a_tray_click_right_after_a_blur_hide_keeps_the_panel_closed() {
        let just_now = Some(BLUR_CLICK_GRACE / 2);
        assert_eq!(decide_toggle(false, "tray", just_now), Toggle::StayClosed);
        // ショートカットは同じ操作の続きではない
        assert_eq!(decide_toggle(false, "shortcut", just_now), Toggle::Show);
    }

    #[test]
    fn a_tray_click_after_the_grace_period_opens_the_panel() {
        let later = Some(BLUR_CLICK_GRACE + Duration::from_millis(1));
        assert_eq!(decide_toggle(false, "tray", later), Toggle::Show);
    }

    #[test]
    fn a_failed_resize_is_retried_at_the_same_width() {
        let fitted = Mutex::new(None);
        let calls = Cell::new(0);

        let first = resize_if_changed(&fitted, 900.0, || {
            calls.set(calls.get() + 1);
            Err("set_size に失敗".to_owned())
        });
        let second = resize_if_changed(&fitted, 900.0, || {
            calls.set(calls.get() + 1);
            Ok(())
        });

        assert!(first.is_err());
        assert_eq!(second, Ok(true));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_resized_width_is_not_applied_again() {
        let fitted = Mutex::new(None);
        let calls = Cell::new(0);
        let resize = || {
            calls.set(calls.get() + 1);
            Ok(())
        };

        assert_eq!(resize_if_changed(&fitted, 900.0, resize), Ok(true));
        assert_eq!(resize_if_changed(&fitted, 900.0, resize), Ok(false));
        assert_eq!(resize_if_changed(&fitted, 960.0, resize), Ok(true));
        assert_eq!(calls.get(), 2);
    }
}

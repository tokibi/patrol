//! パネルのウィンドウを、アクティブ化しない NSPanel に変える(全Space・フルスクリーンアプリの上・
//! アプリをアクティブにせずにキー入力を受ける)。Swift版の CenteredPanelController と同じ振る舞い。
// tauri_panel! の構文が戻り値の型 `-> ()` を要求するため、clippy の unused_unit が出る
#![allow(
    clippy::unused_unit,
    reason = "The `tauri_panel!` syntax requires the return type `-> ()`"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "Only this module operates on NSPanel directly. Outside it, use `panel::show` / `panel::hide`"
)]

use std::ptr::NonNull;

use block2::RcBlock;
// MainThreadMarker と NSEvent は tauri_panel! が取り込む
use objc2_app_kit::{NSCursor, NSEventMask};
use tauri::{AppHandle, Manager};
use tauri_nspanel::{
    tauri_panel, CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt,
};

use crate::PANEL;

tauri_panel! {
    panel!(PatrolPanel {
        config: {
            can_become_key_window: true,
            is_floating_panel: true
        }
    })

    panel_event!(PatrolPanelEvents {
        window_did_resign_key(notification: &NSNotification) -> ()
    })
}

pub fn convert(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_webview_window(PANEL).expect("panel window");
    let panel = window.to_panel::<PatrolPanel>()?;
    panel.set_level(PanelLevel::Floating.value());
    // NSPanelは既定でアプリが非アクティブになると自動で隠れ、`panel::hide` を通らない。
    // 表示中かどうかは `PanelState::visible` が持つため、隠れる経路を `panel::hide` だけにする
    panel.set_hides_on_deactivate(false);
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .can_join_all_spaces()
            .full_screen_auxiliary()
            .into(),
    );
    if let Err(e) = panel.add_style_mask(StyleMask::empty().nonactivating_panel().into()) {
        eprintln!("[patrol] nonactivating のスタイルマスクを設定できない: {e:?}");
    }
    let handler = PatrolPanelEvents::new();
    let h = app.clone();
    handler.window_did_resign_key(move |_| {
        let h2 = h.clone();
        let _ = h.run_on_main_thread(move || super::on_blur(&h2));
    });
    panel.set_event_handler(Some(handler.as_ref()));
    keep_cursor_while_moving(std::ptr::from_ref(panel.as_panel()) as usize);
    Ok(())
}

/// パネルの上でマウスが動くたびに、WebView が最後に選んだカーソルを設定し直す。
/// パネルはアプリをアクティブにしないので、開いている間も最前面は別のアプリのままで、マウスが動くとカーソルが
/// 矢印に戻される。WebKit は最後に設定したカーソル(`NSCursor.currentCursor`)と同じなら設定し直さないため、
/// 境界線の上でもリサイズのカーソルが矢印に戻ったまま、ドラッグだけが効いていた。
/// 設定し直すまでの短い間は矢印が見えるので、マウスを動かしている間は少しちらつく。
/// `SetsCursorInBackground`(CGS の接続プロパティ)を立てても変わらなかった。
/// Swift版も、ハンドルの上でマウスが動くたびにカーソルを設定し直していた
fn keep_cursor_while_moving(panel: usize) {
    let handler = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // ローカルモニタはメインスレッドで呼ばれる
        let mtm = MainThreadMarker::new().expect("local monitor on the main thread");
        // SAFETY: AppKit が渡すイベントは、ハンドラが返るまで有効
        let window = unsafe { event.as_ref() }.window(mtm);
        if window.is_some_and(|w| std::ptr::from_ref(&*w).cast::<()>() as usize == panel) {
            NSCursor::currentCursor().set();
        }
        event.as_ptr()
    });
    // SAFETY: ハンドラは受け取ったイベントをそのまま返し、イベントの流れを変えない
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged,
            &handler,
        )
    };
    // アプリが終わるまで外さない
    std::mem::forget(monitor);
}

/// パネルを表示してキーにする。パネルがなければ何もせず偽を返す
pub fn show(app: &AppHandle) -> bool {
    let Ok(p) = app.get_webview_panel(PANEL) else {
        return false;
    };
    // `show_and_make_key` は使わない。あれは先に contentView を first responder にしようとするが、
    // contentView は WebView の親(WryWebViewParent)で first responder になれないため、first responder が
    // いったんウィンドウに移る。キーにしたときに AppKit がキービューを選び直し、WebKit はそれを
    // キーボードでの移動とみなして最初のボタン(同期)にフォーカスを入れるので、開くたびにフォーカスリングが出た。
    // WebView はウィンドウを作ったときから first responder なので、前面に出してキーにするだけでよい
    p.order_front_regardless();
    p.make_key_window();
    true
}

pub fn hide(app: &AppHandle) {
    if let Ok(p) = app.get_webview_panel(PANEL) {
        p.hide();
    }
}

/// モーダルを前面に出すため、アプリを有効化する(パネルは非アクティブ化パネルなので、アプリは非アクティブのことがある)
pub fn activate_app() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // macOS 14未満にも有効化の要求がある方を使う
    #[allow(
        deprecated,
        reason = "Uses `activateIgnoringOtherApps`, because activation is also requested on macOS earlier than 14"
    )]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}

/// パネルへキーを戻す
pub fn make_key(app: &AppHandle) {
    if let Ok(p) = app.get_webview_panel(PANEL) {
        p.make_key_and_order_front();
    }
}

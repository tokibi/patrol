//! Turns the panel window into a non-activating NSPanel (on all Spaces, above full-screen apps, and
//! receiving key input without activating the app). The same behavior as the Swift app's CenteredPanelController.
// The `tauri_panel!` syntax requires the return type `-> ()`, which triggers clippy's unused_unit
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
// `tauri_panel!` pulls in MainThreadMarker and NSEvent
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
    // By default an NSPanel hides itself when the app becomes inactive, and that does not go through `panel::hide`.
    // `PanelState::visible` holds whether the panel is visible, so `panel::hide` is the only path that hides it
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

/// Every time the mouse moves over the panel, sets the cursor that the WebView chose last again.
/// The panel does not activate the app, so another app stays frontmost while the panel is open, and when the mouse moves the cursor
/// goes back to the arrow. WebKit does not set the cursor again when it equals the last one it set (`NSCursor.currentCursor`),
/// so even over the border the resize cursor stayed an arrow, and only the drag worked.
/// The arrow is visible for a short time until it is set again, so it flickers a little while the mouse moves.
/// Turning on `SetsCursorInBackground` (a CGS connection property) did not change anything.
/// The Swift app also set the cursor again every time the mouse moved over the handle
fn keep_cursor_while_moving(panel: usize) {
    let handler = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // The local monitor is called on the main thread
        let mtm = MainThreadMarker::new().expect("local monitor on the main thread");
        // SAFETY: the event that AppKit passes is valid until the handler returns
        let window = unsafe { event.as_ref() }.window(mtm);
        if window.is_some_and(|w| std::ptr::from_ref(&*w).cast::<()>() as usize == panel) {
            NSCursor::currentCursor().set();
        }
        event.as_ptr()
    });
    // SAFETY: the handler returns the received event as it is and does not change the event flow
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged,
            &handler,
        )
    };
    // It is never removed until the app ends
    std::mem::forget(monitor);
}

/// Shows the panel and makes it key. If there is no panel, it does nothing and returns false
pub fn show(app: &AppHandle) -> bool {
    let Ok(p) = app.get_webview_panel(PANEL) else {
        return false;
    };
    // It does not use `show_and_make_key`. That tries to make the contentView the first responder first,
    // but the contentView is the parent of the WebView (WryWebViewParent) and cannot become the first responder, so the first responder
    // moves to the window for a moment. When the panel becomes key, AppKit chooses the key view again, and WebKit takes that as
    // keyboard navigation and focuses the first button (sync), so a focus ring appeared every time the panel opened.
    // The WebView has been the first responder since the window was created, so it is enough to bring the panel to the front and make it key
    p.order_front_regardless();
    p.make_key_window();
    true
}

pub fn hide(app: &AppHandle) {
    if let Ok(p) = app.get_webview_panel(PANEL) {
        p.hide();
    }
}

/// Activates the app to bring a modal to the front (the panel is a non-activating panel, so the app may be inactive)
pub fn activate_app() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // Uses the variant that also has an activation request for versions before macOS 14
    #[allow(
        deprecated,
        reason = "Uses `activateIgnoringOtherApps`, because activation is also requested on macOS earlier than 14"
    )]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}

/// Gives the key back to the panel
pub fn make_key(app: &AppHandle) {
    if let Ok(p) = app.get_webview_panel(PANEL) {
        p.make_key_and_order_front();
    }
}

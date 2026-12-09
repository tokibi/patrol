//! Variant B on macOS: turn the panel window into a nonactivating NSPanel, the way Patrol's
//! CenteredPanelController does it in AppKit (all Spaces, above full-screen apps, key focus
//! without activating the app).
use tauri::{AppHandle, Manager};
use tauri_nspanel::{tauri_panel, CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt};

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
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .can_join_all_spaces()
            .full_screen_auxiliary()
            .into(),
    );
    if let Err(e) = panel.add_style_mask(StyleMask::empty().nonactivating_panel().into()) {
        crate::log(app, format!("nonactivating style mask rejected: {e:?}"));
    }
    let handler = PatrolPanelEvents::new();
    let h = app.clone();
    handler.window_did_resign_key(move |_| {
        let h2 = h.clone();
        let _ = h.run_on_main_thread(move || crate::on_blur(&h2));
    });
    panel.set_event_handler(Some(handler.as_ref()));
    Ok(())
}

pub fn is_visible(app: &AppHandle) -> bool {
    app.get_webview_panel(PANEL).map(|p| p.is_visible()).unwrap_or(false)
}

pub fn show(app: &AppHandle) {
    if let Ok(p) = app.get_webview_panel(PANEL) {
        p.show_and_make_key();
    }
}

pub fn hide(app: &AppHandle) {
    if let Ok(p) = app.get_webview_panel(PANEL) {
        p.hide();
    }
}

/// Sets the status item's image at its real size in points. Tauri's tray API reads an image at one pixel
/// per point, so the label's 2x PNG would be drawn twice as large (capped at 22pt), and a 1x PNG is blurry
/// on a Retina display. Patrol hands AppKit a 2x image sized in points (MenuBarLabel, ImageRenderer.scale = 2).
pub fn set_status_item_image(app: &AppHandle, png: Vec<u8>, width_pt: f64, height_pt: f64) -> Result<(), String> {
    use objc2::AllocAnyThread;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_foundation::{NSData, NSSize};

    let tray = app.tray_by_id(crate::TRAY).ok_or("no tray")?;
    tray.with_inner_tray_icon(move |inner| -> Result<(), String> {
        let item = inner.ns_status_item().ok_or("no status item")?;
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let data = NSData::with_bytes(&png);
        let image = NSImage::initWithData(NSImage::alloc(), &data).ok_or("not an image")?;
        image.setSize(NSSize::new(width_pt, height_pt));
        image.setTemplate(true);
        item.button(mtm).ok_or("no status item button")?.setImage(Some(&image));
        Ok(())
    })
    .map_err(|e| e.to_string())?
}

/// For the log: the status item button's width and the widths of the views over it (tray-icon's click
/// tracking view among them), to confirm the whole label is clickable.
pub fn status_item_frames(app: &AppHandle) -> String {
    use objc2::MainThreadMarker;
    let Some(tray) = app.tray_by_id(crate::TRAY) else { return "no tray".into() };
    tray.with_inner_tray_icon(|inner| {
        let Some(item) = inner.ns_status_item() else { return "no status item".to_string() };
        let Some(mtm) = MainThreadMarker::new() else { return "not on the main thread".to_string() };
        let Some(button) = item.button(mtm) else { return "no button".to_string() };
        let subviews: Vec<String> = button.subviews().iter().map(|v| format!("{:.1}", v.frame().size.width)).collect();
        format!("button {:.1}pt, subviews [{}]", button.frame().size.width, subviews.join(", "))
    })
    .unwrap_or_else(|e| e.to_string())
}


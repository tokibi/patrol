//! メニューバーのステータスアイテム(Swift版の `AppController` のstatus item部分)。
//! ラベル画像の設定、左クリックの解釈、右クリックのメニュー(今すぐ同期・終了)を担う。
//! ラベルの並べ方とクリックの解釈は `menu_bar_label`、描画は `menu_bar_label::appkit`。
//! コアとの接続は `StatusItemCallbacks` で受け取る(配線は呼び出し側が行う)。
use std::sync::Mutex;

use patrol_core::ids::ChannelId;
use patrol_core::locale::Locale;
use patrol_core::{Action, MenuBarState};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, PhysicalPosition, Rect, Wry,
};

use crate::copy::MenuText;
use crate::menu_bar_label::{self, SegmentHit};
use crate::revision::{LatestRevision, Revisions};
use crate::{ipc, panel, CoreState};

const TRAY_ID: &str = "main";
const MENU_REFRESH: &str = "refresh";
const MENU_QUIT: &str = "quit";

/// ステータスアイテムからコアへの接続
pub struct StatusItemCallbacks {
    /// いま選択中のチャンネル(Swift版の `state.effectiveSelectedChannelID`)。
    /// パネルが開いた状態で別チャンネルのセグメントをクリックしたかどうかの判定に使う
    pub selected_channel: Box<dyn Fn() -> Option<ChannelId> + Send + Sync>,
    /// セグメントのクリックでチャンネルを選択する(Swift版の `state.setSelectedChannel`)
    pub on_select: Box<dyn Fn(ChannelId) + Send + Sync>,
    /// 右クリックメニューの「今すぐ同期」(Swift版の `refreshNow`)
    pub on_refresh: Box<dyn Fn() + Send + Sync>,
}

impl StatusItemCallbacks {
    /// コアにつなぐ。選択と同期はコアの操作(`SelectChannel` / `RefreshNow`)として呼び出す
    pub fn for_core(app: &AppHandle) -> Self {
        let reader = app.clone();
        let selector = app.clone();
        let refresher = app.clone();
        Self {
            selected_channel: Box::new(move || {
                let core = reader.state::<CoreState>();
                #[expect(
                    clippy::disallowed_methods,
                    reason = "Only reads the selected channel to decide on the click and does not show it on screen. Revision order does not matter"
                )]
                let view = core.0.lock().unwrap().view();
                view.sidebar.selected_channel_id
            }),
            on_select: Box::new(move |channel_id| {
                dispatch(&selector, Action::SelectChannel { channel_id });
            }),
            on_refresh: Box::new(move || dispatch(&refresher, Action::RefreshNow)),
        }
    }
}

fn dispatch(app: &AppHandle, action: Action) {
    if let Err(error) = ipc::apply(app, action) {
        eprintln!("[patrol] メニューバーからの操作に失敗: {error}");
    }
}

/// 最後に設定したラベルの画像幅と、セグメントのクリック判定範囲
#[derive(Default)]
struct Geometry {
    width: f64,
    hits: Vec<SegmentHit>,
}

struct StatusItem {
    callbacks: StatusItemCallbacks,
    refresh_item: MenuItem<Wry>,
    quit_item: MenuItem<Wry>,
    geometry: Mutex<Geometry>,
    /// 最後にラベルへ反映した版。メインスレッドの上で確認するので、古い版は新しい版のラベルを上書きしない
    applied: LatestRevision,
}

pub fn build(app: &App, callbacks: StatusItemCallbacks) -> tauri::Result<()> {
    let text = MenuText::of(app.state::<CoreState>().0.lock().unwrap().locale());
    let refresh_item = MenuItem::with_id(app, MENU_REFRESH, text.refresh, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, text.quit, true, Some("CmdOrCtrl+Q"))?;
    // statusItem.menuを常設すると左クリックまでメニュー表示になるため、左クリックでは出さない。右クリックでメニューが出る
    let menu = Menu::with_items(
        app,
        &[
            &refresh_item,
            &PredefinedMenuItem::separator(app)?,
            &quit_item,
        ],
    )?;
    app.manage(StatusItem {
        callbacks,
        refresh_item,
        quit_item,
        geometry: Mutex::default(),
        applied: LatestRevision::default(),
    });
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon)
        .tooltip("Patrol")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_REFRESH => (app.state::<StatusItem>().callbacks.on_refresh)(),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                rect,
                ..
            } = event
            {
                on_left_click(tray.app_handle(), position, rect);
            }
        })
        .build(app)?;
    // 保存済みのスナップショットがあれば、最初のポーリングを待たずにその件数を出す
    let initial = app
        .state::<Revisions>()
        .snapshot(&app.state::<CoreState>().0);
    set_label(app.handle(), initial.revision, initial.menu_bar);
    Ok(())
}

/// 右クリックメニューの文言を、言語に合わせて差し替える(`Effect::ApplyLocale`)
pub fn apply_locale(app: &AppHandle, locale: Locale) {
    let item = app.state::<StatusItem>();
    let text = MenuText::of(locale);
    if let Err(error) = item
        .refresh_item
        .set_text(text.refresh)
        .and_then(|()| item.quit_item.set_text(text.quit))
    {
        eprintln!("[patrol] メニューの文言を切り替えられない: {error}");
    }
}

/// ラベルを描き直してステータスアイテムに設定する。どのスレッドからでも呼べる。
/// `revision` は `Revisions::snapshot` が付けた版。反映済みの版より古ければ何もしない(確認はメインスレッドで行う)。
/// macOS以外には描画がなく、起動時のアイコンのまま
pub fn set_label(app: &AppHandle, revision: u64, label: MenuBarState) {
    #[cfg(target_os = "macos")]
    if let Err(error) = apply_label(app, revision, label) {
        eprintln!("[patrol] メニューバーのラベルを設定できない: {error}");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, revision, label);
}

#[cfg(target_os = "macos")]
fn apply_label(app: &AppHandle, revision: u64, label: MenuBarState) -> Result<(), String> {
    use objc2::MainThreadMarker;

    let tray = app.tray_by_id(TRAY_ID).ok_or("トレイがない")?;
    let applier = app.clone();
    // 描画とボタンへの設定はメインスレッドで行う(`with_inner_tray_icon` がメインスレッドで実行する)。
    // 版の確認とクリック判定の範囲の更新も、画像の設定と同じメインスレッドの中で行い、反映の順をここで決める。
    // Tauriのトレイ APIは画像を1ピクセル=1ptで読むため、2xの画像が倍の大きさになり、1xではぼやける。
    // ラベルはpt単位の大きさを持つNSImageなので、AppKitのボタンへ直接設定する
    let applied = tray
        .with_inner_tray_icon(move |inner| -> Result<bool, String> {
            let item = applier.state::<StatusItem>();
            if !item.applied.admit(revision) {
                return Ok(false);
            }
            let button = inner.ns_status_item().ok_or("ステータスアイテムがない")?;
            let mtm = MainThreadMarker::new().ok_or("メインスレッドではない")?;
            let rendered = menu_bar_label::appkit::render(&label);
            button
                .button(mtm)
                .ok_or("ステータスアイテムのボタンがない")?
                .setImage(Some(&rendered.image));
            #[cfg(debug_assertions)]
            eprintln!(
                "[patrol] メニューバーのラベル: 版 {revision}、幅 {:.2}pt、範囲 {:?}",
                rendered.width, rendered.hits
            );
            let mut geometry = item.geometry.lock().unwrap();
            geometry.width = rendered.width;
            geometry.hits = rendered.hits;
            Ok(true)
        })
        .map_err(|error| error.to_string())??;
    if !applied {
        return Ok(());
    }
    // 画像の後に呼ぶ。tray-iconはボタンの上に重ねたビューでクリックを受けていて、そのビューの大きさを
    // 自身のsetterの中でだけボタンに合わせる。set_titleもsetterの1つなので、幅が変わっても全体がクリックできる
    tray.set_title(None::<&str>)
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// `statusItemClicked` の左クリック。セグメントを選択し、パネルを切り替える(または選択だけにする)
fn on_left_click(app: &AppHandle, position: PhysicalPosition<f64>, rect: Rect) {
    let item = app.state::<StatusItem>();
    let clicked = clicked_channel(app, &item, position, rect);
    let previous = (item.callbacks.selected_channel)();
    let outcome = menu_bar_label::resolve_click(clicked, previous, panel::is_visible(app));
    if let Some(channel_id) = outcome.select {
        (item.callbacks.on_select)(channel_id);
    }
    if outcome.toggle_panel {
        panel::toggle(app, "tray");
    }
}

/// クリック位置(画面の物理座標)をボタン→画像座標に変換し、チャンネルセグメントに解決する
fn clicked_channel(
    app: &AppHandle,
    item: &StatusItem,
    position: PhysicalPosition<f64>,
    rect: Rect,
) -> Option<ChannelId> {
    let scale = app
        .monitor_from_point(position.x, position.y)
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor());
    let origin = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    let geometry = item.geometry.lock().unwrap();
    menu_bar_label::hit_test(
        &geometry.hits,
        geometry.width,
        size.width / scale,
        (position.x - origin.x) / scale,
    )
}

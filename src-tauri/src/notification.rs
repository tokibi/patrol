//! 通知の配信。Swift版の `UserNotificationPresenter` に対応し、`NotificationContent` を
//! UNUserNotificationCenter(`user-notify` 経由)で出す。通知をクリックするとそのURLをブラウザで開く。
//! UNUserNotificationCenterはバンドル化したアプリでしか使えない。バンドルIDがない起動(`cargo run` など)では
//! `user-notify` がモックに切り替わり、通知は出ない。
use std::collections::HashMap;
use std::sync::Arc;

use patrol_core::notifier::NotificationContent;
use tauri::AppHandle;
use user_notify::{NotificationBuilder, NotificationManager, NotificationResponseAction};

use crate::ipc::is_openable;

/// 通知のuserInfoでURLを運ぶキー(Swift版と同じ)
const URL_KEY: &str = "url";

#[derive(Clone)]
pub struct NotificationPresenter {
    manager: Arc<dyn NotificationManager>,
}

impl NotificationPresenter {
    /// クリック時の処理を登録し、通知の許可を求める(Swift版の `requestAuthorization`)。
    /// 許可を求めるのはアプリが初めて通知を出すときの1回だけで、メインスレッドから呼ぶ必要がある。
    /// 結果は待たない(拒否されても通知が出ないだけで、アプリの動作は変わらない)
    pub fn start(app: &AppHandle) -> Self {
        let manager = user_notify::get_notification_manager(app.config().identifier.clone(), None);
        let registered = manager.register(
            Box::new(|response| {
                if let Some(url) = url_to_open(&response.action, &response.user_info) {
                    if let Err(error) = tauri_plugin_opener::open_url(url, None::<&str>) {
                        eprintln!("[patrol] 通知のURLを開けない: {error}");
                    }
                }
            }),
            Vec::new(),
        );
        if let Err(error) = registered {
            eprintln!("[patrol] 通知のクリック処理を登録できない: {error:?}");
        }
        let asking = manager.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = asking.first_time_ask_for_notification_permission().await {
                eprintln!("[patrol] 通知の許可を求められない: {error:?}");
            }
        });
        Self { manager }
    }

    pub async fn present(&self, content: &NotificationContent) {
        let notification = Notification::from(content);
        let builder = NotificationBuilder::new()
            .title(&notification.title)
            .body(&notification.body)
            .set_user_info(notification.user_info);
        if let Err(error) = self.manager.send_notification(builder).await {
            eprintln!("[patrol] 通知を出せない: {error:?}");
        }
    }
}

/// `user-notify` に渡す内容。`NotificationBuilder` は中身を読めないため、変換の結果をここで検証できるようにしておく
#[derive(Debug, PartialEq, Eq)]
struct Notification {
    title: String,
    body: String,
    user_info: HashMap<String, String>,
}

impl From<&NotificationContent> for Notification {
    /// タイトルと本文をそのまま渡し、URLがあればuserInfoの `url` に入れる
    fn from(content: &NotificationContent) -> Self {
        Self {
            title: content.title.clone(),
            body: content.body.clone(),
            user_info: content
                .url
                .iter()
                .map(|url| (URL_KEY.to_owned(), url.as_str().to_owned()))
                .collect(),
        }
    }
}

/// 通知のクリックで開くURL。通知本体のクリック(既定のアクション)だけが対象で、
/// userInfoに `url` がない、またはhttp(s)のURLでない場合は開かない(`open_url` と同じ `is_openable` の判定)
fn url_to_open<'a>(
    action: &NotificationResponseAction,
    user_info: &'a HashMap<String, String>,
) -> Option<&'a str> {
    if *action != NotificationResponseAction::Default {
        return None;
    }
    let url = user_info.get(URL_KEY)?;
    is_openable(url).then_some(url.as_str())
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;

    fn content(url: Option<&str>) -> NotificationContent {
        NotificationContent {
            title: "レビューに追加".to_owned(),
            body: "owner/repo #12 fix the thing".to_owned(),
            url: url.map(|url| Url::parse(url).unwrap()),
        }
    }

    #[test]
    fn the_url_travels_in_the_user_info() {
        let notification = Notification::from(&content(Some("https://github.com/o/r/pull/12")));
        assert_eq!(notification.title, "レビューに追加");
        assert_eq!(notification.body, "owner/repo #12 fix the thing");
        assert_eq!(
            notification.user_info,
            HashMap::from([(
                "url".to_owned(),
                "https://github.com/o/r/pull/12".to_owned()
            )])
        );
    }

    #[test]
    fn a_notification_without_a_url_has_no_user_info() {
        assert!(Notification::from(&content(None)).user_info.is_empty());
    }

    #[test]
    fn clicking_the_notification_opens_its_url() {
        let info = HashMap::from([(
            "url".to_owned(),
            "https://github.com/o/r/pull/12".to_owned(),
        )]);
        assert_eq!(
            url_to_open(&NotificationResponseAction::Default, &info),
            Some("https://github.com/o/r/pull/12")
        );
    }

    #[test]
    fn nothing_opens_without_a_clickable_url() {
        let info = HashMap::from([("url".to_owned(), "https://github.com/o/r".to_owned())]);
        assert_eq!(
            url_to_open(&NotificationResponseAction::Dismiss, &info),
            None
        );
        assert_eq!(
            url_to_open(&NotificationResponseAction::Other("x".to_owned()), &info),
            None
        );
        assert_eq!(
            url_to_open(&NotificationResponseAction::Default, &HashMap::new()),
            None
        );
        let broken = HashMap::from([("url".to_owned(), "not a url".to_owned())]);
        assert_eq!(
            url_to_open(&NotificationResponseAction::Default, &broken),
            None
        );
    }

    #[test]
    fn urls_other_than_http_and_https_are_refused() {
        for url in [
            "file:///etc/passwd",
            "x-apple.systempreferences:",
            "javascript:alert(1)",
            "ssh://example.test/",
        ] {
            let info = HashMap::from([("url".to_owned(), url.to_owned())]);
            assert_eq!(
                url_to_open(&NotificationResponseAction::Default, &info),
                None,
                "{url}"
            );
        }
    }
}

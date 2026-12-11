//! 通知の配信。Swift版の `UserNotificationPresenter` に対応し、`NotificationContent` を
//! UNUserNotificationCenterで出す。通知をクリックするとそのURLをブラウザで開く。
//! 音(`.default`)と、アプリが前面にあるときのバナーと音の表示は、`user-notify` が扱えないため
//! `notification/user_notifications.rs` で直接実装している。
//! UNUserNotificationCenterはバンドル化したアプリでしか使えない。バンドルIDがない起動(`cargo run` など)と
//! macOS以外では、通知を出さずに何もしない。
use std::collections::HashMap;

use patrol_core::locale::Locale;
use patrol_core::notifier::NotificationContent;

use crate::copy;
use crate::ipc::is_openable;

#[cfg(target_os = "macos")]
mod user_notifications;

/// 通知のuserInfoでURLを運ぶキー(Swift版と同じ)
const URL_KEY: &str = "url";

#[derive(Clone)]
pub struct NotificationPresenter {
    /// 通知を出せる環境か。バンドルIDがない、またはmacOSでないと `false`
    enabled: bool,
}

impl NotificationPresenter {
    /// クリック時の処理を登録し、通知の許可を求める(Swift版の `requestAuthorization`)。
    /// メインスレッドから呼ぶ必要がある。許可の結果は待たない(拒否されても通知が出ないだけで、アプリの動作は変わらない)
    pub fn start() -> Self {
        #[cfg(target_os = "macos")]
        let enabled = user_notifications::start();
        #[cfg(not(target_os = "macos"))]
        let enabled = false;
        if !enabled {
            eprintln!("[patrol] バンドルされたmacOSアプリではないため、通知は出ない");
        }
        Self { enabled }
    }

    /// 件名は `locale` の言語で文言にする(コアは件名の種類だけを渡す)
    pub async fn present(&self, content: &NotificationContent, locale: Locale) {
        if !self.enabled {
            return;
        }
        #[cfg(target_os = "macos")]
        user_notifications::present(&Notification::new(content, locale));
        #[cfg(not(target_os = "macos"))]
        let _ = (content, locale);
    }
}

/// UNUserNotificationCenterに渡す内容。OSのオブジェクトにする前の形で、変換の結果を検証できるようにしておく
#[derive(Debug, PartialEq, Eq)]
struct Notification {
    title: String,
    body: String,
    user_info: HashMap<String, String>,
}

impl Notification {
    fn new(content: &NotificationContent, locale: Locale) -> Self {
        Self {
            title: copy::notification_title(locale, &content.title),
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
fn url_to_open(is_default_action: bool, url: Option<&str>) -> Option<&str> {
    if !is_default_action {
        return None;
    }
    url.filter(|url| is_openable(url))
}

#[cfg(test)]
mod tests {
    use patrol_core::notifier::NotificationTitle;
    use url::Url;

    use super::*;

    fn content(url: Option<&str>) -> NotificationContent {
        NotificationContent {
            title: NotificationTitle::NewMatch {
                channel: "レビュー".to_owned(),
            },
            body: "owner/repo #12 fix the thing".to_owned(),
            url: url.map(|url| Url::parse(url).unwrap()),
        }
    }

    #[test]
    fn the_url_travels_in_the_user_info() {
        let notification =
            Notification::new(&content(Some("https://github.com/o/r/pull/12")), Locale::Ja);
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
        assert!(Notification::new(&content(None), Locale::Ja)
            .user_info
            .is_empty());
    }

    #[test]
    fn clicking_the_notification_opens_its_url() {
        assert_eq!(
            url_to_open(true, Some("https://github.com/o/r/pull/12")),
            Some("https://github.com/o/r/pull/12")
        );
    }

    #[test]
    fn nothing_opens_without_a_clickable_url() {
        assert_eq!(url_to_open(false, Some("https://github.com/o/r")), None);
        assert_eq!(url_to_open(true, None), None);
        assert_eq!(url_to_open(true, Some("not a url")), None);
    }

    #[test]
    fn urls_other_than_http_and_https_are_refused() {
        for url in [
            "file:///etc/passwd",
            "x-apple.systempreferences:",
            "javascript:alert(1)",
            "ssh://example.test/",
        ] {
            assert_eq!(url_to_open(true, Some(url)), None, "{url}");
        }
    }
}

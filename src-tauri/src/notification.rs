//! Notification delivery. It corresponds to the Swift app's `UserNotificationPresenter` and shows `NotificationContent`
//! through UNUserNotificationCenter. Clicking a notification opens its URL in the browser.
//! `user-notify` cannot handle the sound (`.default`) or showing the banner and sound while the app is in the foreground,
//! so `notification/user_notifications.rs` implements them directly.
//! UNUserNotificationCenter works only in a bundled app. For a launch without a bundle ID (`cargo run` and so on)
//! and on platforms other than macOS, it shows no notification and does nothing.
#![cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        reason = "The `user_notifications` that delivers is macOS-only, and only it and the tests use the conversion here"
    )
)]

use std::collections::HashMap;

use patrol_core::locale::Locale;
use patrol_core::notifier::NotificationContent;

use crate::copy;
use crate::ipc::is_openable;

#[cfg(target_os = "macos")]
mod user_notifications;

/// The key that carries the URL in a notification's userInfo (the same as the Swift app)
const URL_KEY: &str = "url";

#[derive(Clone)]
pub struct NotificationPresenter {
    /// Whether the environment can show notifications. It is `false` without a bundle ID or when not on macOS
    enabled: bool,
}

impl NotificationPresenter {
    /// Registers the click handler and asks for notification permission (the Swift app's `requestAuthorization`).
    /// It must be called from the main thread. It does not wait for the permission result (if denied, notifications just do not appear, and the app behaves the same)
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

    /// The title is turned into text in the language of `locale` (the core passes only the kind of title)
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

/// The content to pass to UNUserNotificationCenter. It stays in the form before it becomes an OS object, so that the result of the conversion can be verified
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

/// The URL to open when a notification is clicked. Only a click on the notification itself (the default action) counts.
/// If userInfo has no `url`, or the URL is not an http(s) URL, nothing opens (the same `is_openable` check as `open_url`)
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

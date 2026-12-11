//! The direct implementation of UNUserNotificationCenter (the Swift app's `UserNotificationPresenter`).
//! As in the Swift app, it adds the default sound to the notification content, asks for permission with `[.alert, .sound]`,
//! and shows notifications with `[.banner, .sound]` even while the app is in the foreground.
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2::{define_class, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_foundation::{NSBundle, NSDictionary, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

use super::{url_to_open, Notification, URL_KEY};

/// The options to request in the notification permission (the Swift app's `[.alert, .sound]`)
const AUTHORIZATION_OPTIONS: UNAuthorizationOptions =
    UNAuthorizationOptions::Alert.union(UNAuthorizationOptions::Sound);
/// The presentation while the app is in the foreground (the Swift app's `[.banner, .sound]`)
const FOREGROUND_PRESENTATION: UNNotificationPresentationOptions =
    UNNotificationPresentationOptions::Banner.union(UNNotificationPresentationOptions::Sound);

define_class!(
    // SAFETY:
    // - The superclass NSObject has no condition on subclassing.
    // - `PatrolNotificationDelegate` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PatrolNotificationDelegate"]
    struct NotificationDelegate;

    unsafe impl NSObjectProtocol for NotificationDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for NotificationDelegate {
        /// Shows the banner and sound even when the app is in the foreground
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present_notification(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion_handler: &block2::Block<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion_handler.call((FOREGROUND_PRESENTATION,));
        }

        /// When a notification is clicked, opens the URL in userInfo in the browser
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive_notification_response(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion_handler: &block2::Block<dyn Fn()>,
        ) {
            open_url_of(response);
            completion_handler.call(());
        }
    }
);

impl NotificationDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: a subclass of `NSObject` with no ivars, and `init` is the standard initializer with no arguments
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// If there is a bundle ID (a bundled app), registers the delegate, asks for permission and returns `true`.
/// Using UNUserNotificationCenter in a process without a bundle raises an exception, so it does nothing and returns `false`
pub(super) fn start() -> bool {
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return false;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("[patrol] メインスレッド以外から通知を開始したため、通知は出ない");
        return false;
    };
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let delegate = NotificationDelegate::new(mtm);
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The center holds the delegate weakly, so it is intentionally leaked to keep it alive until the process ends (it is created only once, at startup)
    std::mem::forget(delegate);

    let block = block2::RcBlock::new(|_granted: Bool, error: *mut NSError| {
        // SAFETY: while the OS calls the block, `error` is null or points to a valid `NSError`
        if let Some(error) = unsafe { error.as_ref() } {
            eprintln!(
                "[patrol] 通知の許可を求められない: {}",
                error.localizedDescription()
            );
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(AUTHORIZATION_OPTIONS, &block);
    true
}

/// Shows one notification. It has no trigger, so it is delivered at once
pub(super) fn present(notification: &Notification) {
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&uuid::Uuid::new_v4().to_string()),
        &content(notification),
        None,
    );
    let block = block2::RcBlock::new(|error: *mut NSError| {
        // SAFETY: while the OS calls the block, `error` is null or points to a valid `NSError`
        if let Some(error) = unsafe { error.as_ref() } {
            eprintln!("[patrol] 通知を出せない: {}", error.localizedDescription());
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, Some(&block));
}

/// The notification content with the title, body, default sound and userInfo
fn content(notification: &Notification) -> Retained<UNMutableNotificationContent> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    if !notification.user_info.is_empty() {
        let (keys, values): (Vec<_>, Vec<_>) = notification
            .user_info
            .iter()
            .map(|(key, value)| (NSString::from_str(key), NSString::from_str(value)))
            .unzip();
        let key_refs: Vec<&NSString> = keys.iter().map(|key| &**key).collect();
        let user_info = NSDictionary::from_slices(
            &key_refs,
            &values.iter().map(|value| &**value).collect::<Vec<_>>(),
        );
        // SAFETY: the key and value types of NSDictionary are only annotations, and the actual objects are the same. Both keys and values are NSString,
        // and the userInfo of `UNNotificationContent` accepts only types that can be written to a plist (NSString)
        let user_info =
            unsafe { Retained::cast_unchecked::<NSDictionary<AnyObject, AnyObject>>(user_info) };
        // SAFETY: the userInfo values are only NSStrings, which can be written to a plist
        unsafe { content.setUserInfo(&user_info) };
    }
    content
}

/// The `url` in userInfo. `None` if it is not a string
fn url_in(user_info: &NSDictionary<AnyObject, AnyObject>) -> Option<String> {
    let key = NSString::from_str(URL_KEY);
    let value = user_info.objectForKey(&key)?;
    value
        .downcast_ref::<NSString>()
        .map(|string| string.to_string())
}

fn open_url_of(response: &UNNotificationResponse) {
    // SAFETY: `UNNotificationDefaultActionIdentifier` is an NSString constant that UserNotifications defines
    let is_default = response
        .actionIdentifier()
        .isEqualToString(unsafe { UNNotificationDefaultActionIdentifier });
    let user_info = response.notification().request().content().userInfo();
    let url = url_in(&user_info);
    if let Some(url) = url_to_open(is_default, url.as_deref()) {
        if let Err(error) = tauri_plugin_opener::open_url(url, None::<&str>) {
            eprintln!("[patrol] 通知のURLを開けない: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use objc2::{sel, ClassType as _};
    use objc2_foundation::{NSNumber, NSString};

    use super::*;

    fn notification(url: Option<&str>) -> Notification {
        Notification {
            title: "レビューに追加".to_owned(),
            body: "owner/repo #12 fix the thing".to_owned(),
            user_info: url
                .map(|url| HashMap::from([(URL_KEY.to_owned(), url.to_owned())]))
                .unwrap_or_default(),
        }
    }

    #[test]
    fn the_content_has_the_title_the_body_and_the_default_sound() {
        let content = content(&notification(None));

        assert_eq!(content.title().to_string(), "レビューに追加");
        assert_eq!(content.body().to_string(), "owner/repo #12 fix the thing");
        // Without a sound, `sound` is `nil` and the notification appears silently
        let sound = content.sound().expect("既定の音が付いていない");
        assert!(sound.isEqual(Some(&UNNotificationSound::defaultSound())));
    }

    #[test]
    fn the_url_in_the_content_comes_back_through_the_user_info() {
        let content = content(&notification(Some("https://github.com/o/r/pull/12")));

        assert_eq!(
            url_in(&content.userInfo()).as_deref(),
            Some("https://github.com/o/r/pull/12")
        );
    }

    #[test]
    fn a_content_without_a_url_has_an_empty_user_info() {
        let content = content(&notification(None));

        assert_eq!(url_in(&content.userInfo()), None);
        assert_eq!(content.userInfo().count(), 0);
    }

    #[test]
    fn a_url_that_is_not_a_string_is_ignored() {
        let key = NSString::from_str(URL_KEY);
        let number = NSNumber::new_i32(1);
        let user_info = NSDictionary::from_slices(&[&*key], &[&*number]);
        // SAFETY: the key and value types are only annotations, and the read checks the value type before using it
        let user_info =
            unsafe { Retained::cast_unchecked::<NSDictionary<AnyObject, AnyObject>>(user_info) };

        assert_eq!(url_in(&user_info), None);
    }

    #[test]
    fn the_delegate_class_registers_with_both_delegate_methods() {
        // When the class is registered, objc2 checks that the method types match the protocol declaration (the main thread is not needed)
        let class = NotificationDelegate::class();

        assert!(class.responds_to(sel!(
            userNotificationCenter:willPresentNotification:withCompletionHandler:
        )));
        assert!(class.responds_to(sel!(
            userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:
        )));
    }

    #[test]
    fn authorization_and_foreground_presentation_match_the_swift_app() {
        // Swift app: requestAuthorization(options: [.alert, .sound]) and willPresent's [.banner, .sound]
        assert_eq!(
            AUTHORIZATION_OPTIONS,
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound
        );
        assert_eq!(
            FOREGROUND_PRESENTATION,
            UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::Sound
        );
    }
}

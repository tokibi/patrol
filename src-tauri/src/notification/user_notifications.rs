//! UNUserNotificationCenterの直接の実装(Swift版の `UserNotificationPresenter`)。
//! Swift版と同じく、通知の内容に既定の音を付け、許可は `[.alert, .sound]` で求め、
//! アプリが前面にあるときも `[.banner, .sound]` で表示する。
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

/// 通知の許可で求める項目(Swift版の `[.alert, .sound]`)
const AUTHORIZATION_OPTIONS: UNAuthorizationOptions =
    UNAuthorizationOptions::Alert.union(UNAuthorizationOptions::Sound);
/// アプリが前面にあるときの表示(Swift版の `[.banner, .sound]`)
const FOREGROUND_PRESENTATION: UNNotificationPresentationOptions =
    UNNotificationPresentationOptions::Banner.union(UNNotificationPresentationOptions::Sound);

define_class!(
    // SAFETY:
    // - スーパークラスのNSObjectに、サブクラス化の条件はない。
    // - `PatrolNotificationDelegate` は `Drop` を実装しない。
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PatrolNotificationDelegate"]
    struct NotificationDelegate;

    unsafe impl NSObjectProtocol for NotificationDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for NotificationDelegate {
        /// アプリが前面にあってもバナーと音を出す
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present_notification(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion_handler: &block2::Block<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion_handler.call((FOREGROUND_PRESENTATION,));
        }

        /// 通知のクリックで、userInfoのURLをブラウザで開く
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
        // SAFETY: ivarのない `NSObject` のサブクラスで、`init` は引数なしの標準の初期化子
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// バンドルIDがある(バンドル化したアプリ)なら、デリゲートを登録して許可を求め、`true` を返す。
/// バンドルがないプロセスでUNUserNotificationCenterを使うと例外になるため、何もせず `false` を返す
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
    // センターはデリゲートを弱く参照するため、プロセスが終わるまで解放しないよう意図して手放す(起動時に1回だけ作る)
    std::mem::forget(delegate);

    let block = block2::RcBlock::new(|_granted: Bool, error: *mut NSError| {
        // SAFETY: OSがブロックを呼ぶ間、`error` はnullか有効な `NSError` を指す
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

/// 通知を1つ出す。トリガーなしで、すぐ配信される
pub(super) fn present(notification: &Notification) {
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&uuid::Uuid::new_v4().to_string()),
        &content(notification),
        None,
    );
    let block = block2::RcBlock::new(|error: *mut NSError| {
        // SAFETY: OSがブロックを呼ぶ間、`error` はnullか有効な `NSError` を指す
        if let Some(error) = unsafe { error.as_ref() } {
            eprintln!("[patrol] 通知を出せない: {}", error.localizedDescription());
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, Some(&block));
}

/// タイトル、本文、既定の音、userInfoを持つ通知の内容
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
        // SAFETY: NSDictionaryのキーと値の型は注釈だけで、実体は同じ。キーと値はどちらもNSStringで、
        // `UNNotificationContent` のuserInfoはplistに書ける型(NSString)だけを要求する
        let user_info =
            unsafe { Retained::cast_unchecked::<NSDictionary<AnyObject, AnyObject>>(user_info) };
        // SAFETY: userInfoの値は、plistに書けるNSStringだけ
        unsafe { content.setUserInfo(&user_info) };
    }
    content
}

/// userInfoの `url`。文字列でなければ `None`
fn url_in(user_info: &NSDictionary<AnyObject, AnyObject>) -> Option<String> {
    let key = NSString::from_str(URL_KEY);
    let value = user_info.objectForKey(&key)?;
    value
        .downcast_ref::<NSString>()
        .map(|string| string.to_string())
}

fn open_url_of(response: &UNNotificationResponse) {
    // SAFETY: `UNNotificationDefaultActionIdentifier` はUserNotificationsが定義する定数のNSString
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
        // 音を付けないと `sound` が `nil` になり、無音で出る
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
        // SAFETY: キーと値の型は注釈だけで、読み取りは値の型を確かめてから使う
        let user_info =
            unsafe { Retained::cast_unchecked::<NSDictionary<AnyObject, AnyObject>>(user_info) };

        assert_eq!(url_in(&user_info), None);
    }

    #[test]
    fn the_delegate_class_registers_with_both_delegate_methods() {
        // クラスの登録時に、メソッドの型がプロトコルの宣言と合うかをobjc2が確かめる(メインスレッドは要らない)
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
        // Swift版: requestAuthorization(options: [.alert, .sound]) と willPresent の [.banner, .sound]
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

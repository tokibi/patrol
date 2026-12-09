import AppKit
import Core
import UserNotifications

/// `UNUserNotificationCenter` のラッパーで、通知のクリック時にURLをブラウザで開く。
@MainActor
final class UserNotificationPresenter: NSObject, UNUserNotificationCenterDelegate {
    private let center = UNUserNotificationCenter.current()

    func requestAuthorization() {
        center.delegate = self
        center.requestAuthorization(options: [.alert, .sound]) { _, error in
            if let error {
                print("notification authorization failed: \(error.localizedDescription)")
            }
        }
    }

    func present(_ content: NotificationContent) {
        let notification = UNMutableNotificationContent()
        notification.title = content.title
        notification.body = content.body
        notification.sound = .default
        if let url = content.url {
            notification.userInfo = ["url": url.absoluteString]
        }
        let request = UNNotificationRequest(
            identifier: UUID().uuidString,
            content: notification,
            trigger: nil
        )
        center.add(request)
    }

    // MARK: - UNUserNotificationCenterDelegate

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse
    ) async {
        let userInfo = response.notification.request.content.userInfo
        guard let urlString = userInfo["url"] as? String,
              let url = URL(string: urlString) else { return }
        await MainActor.run {
            NSWorkspace.shared.open(url)
        }
    }

    /// アプリがフォアグラウンド(ポップオーバー表示中など)でもバナーを表示する
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        [.banner, .sound]
    }
}

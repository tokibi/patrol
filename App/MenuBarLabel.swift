import SwiftUI
import Core

/// メニューバーのセクション別表示: レビュー依頼と通知をアイコン+数値で、
/// CI失敗があるときは警告アイコンを先頭に出す。0件の数値は表示しない。
struct MenuBarLabel: View {
    let state: AppState

    var body: some View {
        HStack(spacing: 6) {
            if state.hasCIFailure {
                Image(systemName: "exclamationmark.triangle.fill")
            }
            segment(icon: "eye", count: state.reviewRequestedCount)
            segment(icon: "bell", count: state.unreadNotificationCount)
        }
    }

    private func segment(icon: String, count: Int) -> some View {
        HStack(spacing: 2) {
            Image(systemName: icon)
            if count > 0 {
                Text("\(count)")
            }
        }
    }
}

import SwiftUI
import Core

/// メニューバーのセクション別表示: レビュー依頼と通知をアイコン+数値で、
/// CI失敗があるときは警告アイコンを先頭に出す。0件の数値は表示しない。
/// MenuBarExtraのlabelはHStackを正しく描画しないことがあるため、Text連結で組み立てる。
struct MenuBarLabel: View {
    let state: AppState

    var body: some View {
        composed
    }

    private var composed: Text {
        var parts: [Text] = []
        if state.hasCIFailure {
            parts.append(Text(Image(systemName: "exclamationmark.triangle.fill")))
        }
        parts.append(segment(icon: "eye", count: state.reviewRequestedCount))
        parts.append(segment(icon: "bell", count: state.unreadNotificationCount))
        return parts.dropFirst().reduce(parts[0]) { $0 + Text(" ") + $1 }
    }

    private func segment(icon: String, count: Int) -> Text {
        let iconText = Text(Image(systemName: icon))
        guard count > 0 else { return iconText }
        // U+2009 (thin space) でアイコンと数値を詰めて並べる
        return iconText + Text("\u{2009}\(count)")
    }
}

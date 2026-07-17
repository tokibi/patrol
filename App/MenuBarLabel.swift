import SwiftUI
import Core

/// メニューバーのセクション別表示: バッジ対象セクションと通知をアイコン+数値で、
/// CI失敗があるときは警告アイコンを先頭に出す。件数は0でも表示する。
/// MenuBarExtraのlabelは複数のImage/Textを並べると描画されないため、
/// ImageRendererで1枚のテンプレート画像に焼いて単一Imageとして渡す。
struct MenuBarLabel: View {
    let state: AppState

    var body: some View {
        Image(nsImage: renderedImage)
    }

    private var renderedImage: NSImage {
        let renderer = ImageRenderer(content: labelContent)
        renderer.scale = 2
        guard let image = renderer.nsImage else { return NSImage() }
        // テンプレート画像にしてメニューバーのライト/ダーク・選択状態に追従させる
        image.isTemplate = true
        return image
    }

    private var labelContent: some View {
        HStack(spacing: 6) {
            if state.hasCIFailure {
                Image(systemName: "exclamationmark.triangle.fill")
            }
            // バッジ対象セクションをそれぞれのアイコン+件数で並べ、最後に未読通知数
            // (「含める」がONのホストの分だけ。全ホストOFFならベルごと出さない)
            ForEach(Array(state.badgeSegments.enumerated()), id: \.offset) { _, badge in
                segment(icon: badge.symbolName, count: badge.count)
            }
            if let count = state.menuBarNotificationCount {
                segment(icon: "bell", count: count)
            }
        }
        .font(.system(size: 13, weight: .medium))
        .foregroundStyle(.black)
        // 幅の提案に負けてTextが「…」に省略されないよう理想サイズで描画させる
        .fixedSize()
        .frame(height: 18)
    }

    private func segment(icon: String, count: Int) -> some View {
        HStack(spacing: 2) {
            Image(systemName: icon)
            Text("\(count)")
        }
    }
}

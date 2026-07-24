import Core
import SwiftUI

/// メニューバーのセクション別表示: バッジ対象セクションをアイコン+数値で、
/// CI失敗があるときは警告アイコンを先頭に出す。件数は0でも表示する。
/// NSStatusItemのボタン画像としてImageRendererで1枚のテンプレート画像に焼く
/// (テンプレート画像にすることでライト/ダーク・選択状態への追従をAppKitに任せる)。
/// 状態変化への追従は呼び出し側(AppController)がwithObservationTrackingで行う。
@MainActor
enum MenuBarLabel {
    static func render(state: AppState) -> NSImage {
        let renderer = ImageRenderer(content: content(state: state))
        renderer.scale = 2
        guard let image = renderer.nsImage, image.size.width > 0 else {
            // 初回ポーリング前(snapshotなし)やバッジ対象チャンネルが無い場合。
            // 空画像だとステータスアイテムが見えなくなるため既定アイコンを出す
            return NSImage(systemSymbolName: "tray", accessibilityDescription: "GHMenubar")
                ?? NSImage()
        }
        image.isTemplate = true
        return image
    }

    private static func content(state: AppState) -> some View {
        HStack(spacing: 6) {
            if state.hasCIFailure {
                Image(systemName: "exclamationmark.triangle.fill")
            }
            // バッジ対象セクションをそれぞれのアイコン+件数で並べる
            ForEach(Array(state.badgeSegments.enumerated()), id: \.offset) { _, badge in
                segment(icon: badge.symbolName, count: badge.count)
            }
        }
        .font(.system(size: 13, weight: .medium))
        .foregroundStyle(.black)
        // 幅の提案に負けてTextが「…」に省略されないよう理想サイズで描画させる
        .fixedSize()
        .frame(height: 18)
    }

    private static func segment(icon: String, count: Int) -> some View {
        HStack(spacing: 2) {
            Image(systemName: icon)
            Text("\(count)")
        }
    }
}

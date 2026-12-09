import Core
import SwiftUI

/// メニューバーのチャンネル別表示: バッジ対象チャンネルをアイコン+数値で、
/// CI失敗がある場合は警告アイコンを先頭に表示する。件数は0でも表示する。
/// NSStatusItemのボタン画像としてImageRendererで1枚のテンプレート画像に焼く
/// (テンプレート画像にすることでライト/ダーク・選択状態への追従をAppKitに任せる)。
/// 状態変化への追従は呼び出し側(AppController)がwithObservationTrackingで行う。
///
/// 画像と一緒に各チャンネルセグメントのX範囲を返す。ボタンは1個で画像も1枚のため、
/// 「どのチャンネルのセグメントをクリックしたか」はこの範囲へのヒットテストで解決する。
@MainActor
enum MenuBarLabel {
    /// チャンネルセグメントのクリック判定範囲(画像座標系のX、ポイント単位)
    struct SegmentHit: Equatable {
        let channelID: UUID
        let range: Range<CGFloat>
    }

    private static let partSpacing: CGFloat = 6

    static func render(state: AppState) -> (image: NSImage, hits: [SegmentHit]) {
        let parts = parts(state: state)
        let renderer = ImageRenderer(content: content(parts: parts))
        renderer.scale = 2
        guard let image = renderer.nsImage, image.size.width > 0 else {
            // 初回ポーリング前(snapshotなし)やバッジ対象チャンネルが無い場合は、
            // 空画像だとステータスアイテムが見えなくなるため、既定アイコンを表示する
            let fallback = NSImage(systemSymbolName: "tray", accessibilityDescription: "Patrol")
                ?? NSImage()
            return (fallback, [])
        }
        image.isTemplate = true
        return (image, hits(of: parts, imageWidth: image.size.width))
    }

    /// 表示は従来通り1枚のHStackとして焼く(パート分割は列挙の共有のため)
    private static func content(parts: [Part]) -> some View {
        HStack(spacing: partSpacing) {
            ForEach(Array(parts.enumerated()), id: \.offset) { _, part in
                part.view
            }
        }
        .font(.system(size: 13, weight: .medium))
        .foregroundStyle(.black)
        // 幅の提案に負けてTextが「…」に省略されないよう理想サイズで描画させる
        .fixedSize()
        .frame(height: 18)
    }

    /// 各パートを単体レンダリングした幅からX範囲を積算する。
    /// 表示と同じ修飾を単体にも適用するため幅は一致するが、ピクセル丸めの誤差に備えて
    /// 実画像幅との比で補正する(誤差はスペーシング6ptに対して十分小さい)
    private static func hits(of parts: [Part], imageWidth: CGFloat) -> [SegmentHit] {
        let widths = parts.map { part in
            let renderer = ImageRenderer(content: styled(part.view))
            renderer.scale = 2
            return renderer.nsImage?.size.width ?? 0
        }
        let computedWidth = widths.reduce(0, +) + partSpacing * CGFloat(max(0, parts.count - 1))
        let scale = computedWidth > 0 ? imageWidth / computedWidth : 1

        var hits: [SegmentHit] = []
        var cursor: CGFloat = 0
        for (part, width) in zip(parts, widths) {
            if let channelID = part.channelID {
                hits.append(SegmentHit(channelID: channelID, range: (cursor * scale)..<((cursor + width) * scale)))
            }
            cursor += width + partSpacing
        }
        return hits
    }

    /// 画像を構成するパートの列挙(表示とヒットテストで同じ列挙を使い、ズレを防ぐ)。
    /// channelID = nil は警告アイコン(クリックしてもチャンネル選択を変えない)
    private struct Part {
        let view: AnyView
        let channelID: UUID?
    }

    private static func parts(state: AppState) -> [Part] {
        var parts: [Part] = []
        if state.hasCIFailure {
            parts.append(Part(view: AnyView(Image(systemName: "exclamationmark.triangle.fill")), channelID: nil))
        }
        // バッジ対象チャンネルをそれぞれのアイコン+件数で並べる
        for badge in state.badgeSegments {
            parts.append(Part(
                view: AnyView(segment(icon: badge.symbolName, count: badge.count)),
                channelID: badge.channelID
            ))
        }
        return parts
    }

    private static func styled(_ view: AnyView) -> some View {
        view
            .font(.system(size: 13, weight: .medium))
            .foregroundStyle(.black)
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

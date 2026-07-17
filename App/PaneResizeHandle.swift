import AppKit
import SwiftUI

/// ドラッグで幅をリサイズする不可視ハンドル。カーソルは `NSTrackingArea` で管理する:
/// SwiftUIのonHover + NSCursor.push/popは再描画のたびに矢印へ戻され、AppKitの
/// cursor rect(`resetCursorRects`)はSwiftUIホスティング下では機能しないため、
/// ハンドル上のマウス移動のたびに設定し直してSwiftUI側の上書きに勝ち続ける。
/// 移動量はスクリーン座標で取る(全体幅の変更中はウィンドウ座標系自体がずれるため)。
struct WidthDragHandle: NSViewRepresentable {
    /// ハンドルを右へドラッグしたとき値が増えるなら+1、減るなら-1
    let sign: CGFloat
    let value: () -> CGFloat
    let onResize: (CGFloat) -> Void
    let onCommit: () -> Void

    func makeNSView(context: Context) -> HandleView {
        HandleView()
    }

    func updateNSView(_ view: HandleView, context: Context) {
        view.sign = sign
        view.value = value
        view.onResize = onResize
        view.onCommit = onCommit
    }

    final class HandleView: NSView {
        var sign: CGFloat = 1
        var value: (() -> CGFloat)?
        var onResize: ((CGFloat) -> Void)?
        var onCommit: (() -> Void)?

        private var baseValue: CGFloat?
        private var baseMouseX: CGFloat?
        private var trackingArea: NSTrackingArea?

        override func updateTrackingAreas() {
            super.updateTrackingAreas()
            if let trackingArea {
                removeTrackingArea(trackingArea)
            }
            let area = NSTrackingArea(
                rect: bounds,
                options: [.mouseEnteredAndExited, .mouseMoved, .cursorUpdate, .activeAlways],
                owner: self,
                userInfo: nil
            )
            addTrackingArea(area)
            trackingArea = area
        }

        override func mouseEntered(with event: NSEvent) { NSCursor.resizeLeftRight.set() }
        override func mouseMoved(with event: NSEvent) { NSCursor.resizeLeftRight.set() }
        override func cursorUpdate(with event: NSEvent) { NSCursor.resizeLeftRight.set() }

        override func mouseExited(with event: NSEvent) {
            // ドラッグ中の一時的な離脱では戻さない(mouseUpで判定する)
            if baseValue == nil {
                NSCursor.arrow.set()
            }
        }

        override func mouseDown(with event: NSEvent) {
            baseValue = value?()
            baseMouseX = NSEvent.mouseLocation.x
        }

        override func mouseDragged(with event: NSEvent) {
            guard let baseValue, let baseMouseX else { return }
            onResize?(baseValue + sign * (NSEvent.mouseLocation.x - baseMouseX))
            // ドラッグがハンドルの外に出てもリサイズカーソルを維持する
            NSCursor.resizeLeftRight.set()
        }

        override func mouseUp(with event: NSEvent) {
            baseValue = nil
            baseMouseX = nil
            onCommit?()
            // ハンドルの外でドラッグを終えたら矢印に戻す
            if !bounds.contains(convert(event.locationInWindow, from: nil)) {
                NSCursor.arrow.set()
            }
        }
    }
}

/// リサイズ可能なペイン境界。見た目は標準Dividerの1pxのまま、
/// ±5pxの不可視ハンドルをオーバーレイで重ねる(レイアウト幅は増やさない)。
struct ResizableDivider: View {
    let sign: CGFloat
    let value: () -> CGFloat
    let onResize: (CGFloat) -> Void
    let onCommit: () -> Void

    var body: some View {
        Divider()
            .overlay {
                WidthDragHandle(sign: sign, value: value, onResize: onResize, onCommit: onCommit)
                    .frame(width: 11)
            }
    }
}

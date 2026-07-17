import AppKit
import SwiftUI

/// ドラッグで幅をリサイズする不可視ハンドル。ドラッグ開始からの累積移動量(右が正)を
/// `onDrag` で通知する。基準値の捕捉とクランプは呼び出し側が行う(境界ドラッグは
/// 隣接2ペインの同時更新=転送なので、単一値の更新APIでは表現できない)。
///
/// カーソルは `NSTrackingArea` で管理する: SwiftUIのonHover + NSCursor.push/popは
/// 再描画のたびに矢印へ戻され、AppKitのcursor rect(`resetCursorRects`)はSwiftUI
/// ホスティング下では機能しないため、ハンドル上のマウス移動のたびに設定し直して
/// SwiftUI側の上書きに勝ち続ける。
/// 移動量はスクリーン座標で取る(全体幅の変更中はウィンドウ座標系自体がずれるため)。
struct WidthDragHandle: NSViewRepresentable {
    let onDrag: (CGFloat) -> Void
    let onCommit: () -> Void

    func makeNSView(context: Context) -> HandleView {
        HandleView()
    }

    func updateNSView(_ view: HandleView, context: Context) {
        view.onDrag = onDrag
        view.onCommit = onCommit
    }

    final class HandleView: NSView {
        var onDrag: ((CGFloat) -> Void)?
        var onCommit: (() -> Void)?

        private var baseMouseX: CGFloat?
        private var trackingArea: NSTrackingArea?

        /// ウィンドウが非キーのときの最初のクリックはデフォルトではアクティベーションに
        /// 消費されmouseDownが届かない(=初回ドラッグが不発になる)ため、受け取る
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        /// ハンドル上のドラッグがウィンドウ移動と解釈されないようにする
        /// (非opaqueなNSViewのデフォルトはtrue)
        override var mouseDownCanMoveWindow: Bool { false }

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
            if baseMouseX == nil {
                NSCursor.arrow.set()
            }
        }

        override func mouseDown(with event: NSEvent) {
            baseMouseX = NSEvent.mouseLocation.x
        }

        override func mouseDragged(with event: NSEvent) {
            guard let baseMouseX else { return }
            onDrag?(NSEvent.mouseLocation.x - baseMouseX)
            // ドラッグがハンドルの外に出てもリサイズカーソルを維持する
            NSCursor.resizeLeftRight.set()
        }

        override func mouseUp(with event: NSEvent) {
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
    let onDrag: (CGFloat) -> Void
    let onCommit: () -> Void

    var body: some View {
        Divider()
            .overlay {
                WidthDragHandle(onDrag: onDrag, onCommit: onCommit)
                    .frame(width: 11)
            }
    }
}

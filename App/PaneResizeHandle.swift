import AppKit
import SwiftUI

/// ドラッグで幅をリサイズする不可視ハンドル。ドラッグ開始からの累積移動量(右が正)を
/// `onDrag` で通知する。基準値の捕捉とクランプは呼び出し側が行う(境界ドラッグは
/// 隣接2ペインの同時更新=転送なので、単一値の更新APIでは表現できない)。
///
/// マウスイベントは**ローカルイベントモニタ**で捕まえて消費する: SwiftUIのNSHostingViewは
/// ルートにジェスチャ認識器(.draggable / onTapGesture / dropDestination等)を張っており、
/// hitTestがこのビューを返してもmouseDownが届かないことがある(Task 30の実測:
/// hitTest到達・mouseDown不達)。モニタはウィンドウ分配前にイベントを受けるため
/// 認識器と競合しない(右クリックメニューと同じ手法)。
///
/// カーソルは `NSTrackingArea` で管理する: SwiftUIのonHover + NSCursor.push/popは
/// 再描画のたびに矢印へ戻され、AppKitのcursor rect(`resetCursorRects`)はSwiftUI
/// ホスティング下では機能しないため、ハンドル上のマウス移動のたびに設定し直して
/// SwiftUI側の上書きに勝ち続ける。
/// 移動量はスクリーン座標で取る(全体幅の変更中はウィンドウ座標系自体がずれるため)。
struct WidthDragHandle: NSViewRepresentable {
    let onDrag: (CGFloat) -> Void
    let onCommit: () -> Void
    /// 縦リサイズ(下方向が正)にする。デフォルトは横(右方向が正)
    var axis: Axis = .horizontal

    func makeNSView(context: Context) -> HandleView {
        HandleView()
    }

    func updateNSView(_ view: HandleView, context: Context) {
        view.onDrag = onDrag
        view.onCommit = onCommit
        view.axis = axis
    }

    final class HandleView: NSView {
        var onDrag: ((CGFloat) -> Void)?
        var onCommit: (() -> Void)?
        var axis: Axis = .horizontal

        private var baseMousePosition: CGFloat?
        private var trackingArea: NSTrackingArea?
        private var eventMonitor: Any?

        /// ハンドル上のドラッグがウィンドウ移動と解釈されないようにする
        /// (非opaqueなNSViewのデフォルトはtrue)
        override var mouseDownCanMoveWindow: Bool { false }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil {
                if let eventMonitor {
                    NSEvent.removeMonitor(eventMonitor)
                    self.eventMonitor = nil
                }
            } else if eventMonitor == nil {
                eventMonitor = NSEvent.addLocalMonitorForEvents(
                    matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp]
                ) { event in
                    let consumed = MainActor.assumeIsolated { [weak self] in
                        self?.consume(event) ?? false
                    }
                    return consumed ? nil : event
                }
            }
        }

        /// 軸に沿ったマウス位置(スクリーン座標)。縦はYが上向きなので符号は使用側で反転する
        private var mousePosition: CGFloat {
            axis == .horizontal ? NSEvent.mouseLocation.x : NSEvent.mouseLocation.y
        }

        private var resizeCursor: NSCursor {
            axis == .horizontal ? .resizeLeftRight : .resizeUpDown
        }

        /// trueを返したイベントは消費され、SwiftUI側のジェスチャ認識に渡らない
        private func consume(_ event: NSEvent) -> Bool {
            switch event.type {
            case .leftMouseDown:
                guard event.window === window,
                      bounds.contains(convert(event.locationInWindow, from: nil)) else { return false }
                baseMousePosition = mousePosition
                return true
            case .leftMouseDragged:
                guard let baseMousePosition else { return false }
                // 横は右が正。縦はスクリーンYが上向きなので反転し、下が正になるようにする
                let delta = mousePosition - baseMousePosition
                onDrag?(axis == .horizontal ? delta : -delta)
                // ドラッグがハンドルの外に出てもリサイズカーソルを維持する
                resizeCursor.set()
                return true
            case .leftMouseUp:
                guard baseMousePosition != nil else { return false }
                baseMousePosition = nil
                onCommit?()
                // ハンドルの外でドラッグを終えたら矢印に戻す
                if !bounds.contains(convert(event.locationInWindow, from: nil)) {
                    NSCursor.arrow.set()
                }
                return true
            default:
                return false
            }
        }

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

        override func mouseEntered(with event: NSEvent) { resizeCursor.set() }
        override func mouseMoved(with event: NSEvent) { resizeCursor.set() }
        override func cursorUpdate(with event: NSEvent) { resizeCursor.set() }

        override func mouseExited(with event: NSEvent) {
            // ドラッグ中の一時的な離脱では戻さない(mouseUpで判定する)
            if baseMousePosition == nil {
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

/// リサイズ可能な水平境界(縦方向のドラッグで上下の高さ配分を調整する)。
/// 見た目は標準Dividerの1pxのまま、±5pxの不可視ハンドルをオーバーレイで重ねる。
struct ResizableHorizontalDivider: View {
    let onDrag: (CGFloat) -> Void
    let onCommit: () -> Void

    var body: some View {
        Divider()
            .overlay {
                WidthDragHandle(onDrag: onDrag, onCommit: onCommit, axis: .vertical)
                    .frame(height: 11)
            }
    }
}

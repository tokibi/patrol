import AppKit
import SwiftUI

/// ドラッグで幅をリサイズする不可視ハンドル。ドラッグ開始からの累積移動量(右が正)を
/// `onDrag` で通知する。基準値の捕捉とクランプは呼び出し側が行う(境界ドラッグは
/// 隣接2ペインの同時更新=転送のため、単一値の更新APIでは表現できない)。
///
/// SwiftUIのNSHostingViewはルートにジェスチャ認識器(.draggable / onTapGesture /
/// dropDestination等)を張っており、hitTestがこのビューを返してもmouseDownが届かない
/// ことがあるため(Task 30の実測: hitTest到達・mouseDown不達)、マウスイベントは
/// **ローカルイベントモニタ**で捕捉して消費する。モニタはウィンドウ分配前にイベントを
/// 受けるため、認識器と競合しない(右クリックメニューと同じ手法)。
///
/// SwiftUIのonHover + NSCursor.push/popは再描画のたびに矢印へ戻され、AppKitの
/// cursor rect(`resetCursorRects`)はSwiftUIホスティング下では機能しないため、
/// カーソルは `NSTrackingArea` で管理し、ハンドル上のマウス移動のたびに設定し直して
/// SwiftUI側の上書きに勝ち続ける。
/// 全体幅の変更中はウィンドウ座標系自体がずれるため、移動量はスクリーン座標で取得する。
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

        /// マウスのX位置(スクリーン座標)
        private var mousePosition: CGFloat {
            NSEvent.mouseLocation.x
        }

        private var resizeCursor: NSCursor { .resizeLeftRight }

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
                onDrag?(mousePosition - baseMousePosition)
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

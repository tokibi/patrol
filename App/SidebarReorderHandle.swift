import AppKit
import SwiftUI

/// サイドバーの行(クエリ行・チャンネル見出し)をドラッグで並び替えるためのハンドル。
/// スクロール領域の背面に敷き、行フレーム(ビューポート座標・上原点)で判定する。
/// 掴んだ行の解釈(クエリの行移動かチャンネルのグループ移動か)は呼び出し側が行う。
///
/// システムのドラッグ&ドロップ(draggable/dropDestination/NSDraggingDestination)は
/// 使わず、ローカルイベントモニタ方式で実装する。当初は旧MenuBarExtraモードで
/// ドラッグ配送が届かなかったため(セッションは開始されるがdraggingEnteredがどの
/// ビューにも呼ばれない、と実測)この方式を採用したが、現在の浮遊パネル単独構成でも
/// 実装を変更する動機はないため踏襲している。消費するとSwiftUI側のジェスチャ状態が
/// 崩れて次のクリックを取りこぼすため、イベントは一切消費しない(観察のみ)。
/// 行のクリック(ジャンプ)は移動を伴うとタップ判定が自然に失敗するため、
/// 素通ししても並び替えと二重発火しない(実測)。
struct SidebarReorderHandle: NSViewRepresentable {
    /// 行id(uuidString)→ビューポート座標のフレーム
    var rowFrames: [String: CGRect]
    /// 並び替えドラッグが始まった(引数はドラッグ中の行id)
    var onBegin: (String) -> Void
    /// ドラッグ中(引数はビューポート座標のY)
    var onUpdate: (CGFloat) -> Void
    /// ドラッグ終了(引数はビューポート座標のY)。開始していなければ呼ばれない
    var onEnd: (CGFloat) -> Void

    func makeNSView(context: Context) -> ReorderView {
        ReorderView()
    }

    func updateNSView(_ view: ReorderView, context: Context) {
        view.rowFrames = rowFrames
        view.onBegin = onBegin
        view.onUpdate = onUpdate
        view.onEnd = onEnd
    }

    final class ReorderView: NSView {
        var rowFrames: [String: CGRect] = [:]
        var onBegin: ((String) -> Void)?
        var onUpdate: ((CGFloat) -> Void)?
        var onEnd: ((CGFloat) -> Void)?

        private var pressedRowID: String?
        private var pressPoint: CGPoint?
        private var isReordering = false
        private var eventMonitor: Any?

        /// SwiftUIの座標(上原点)と揃える
        override var isFlipped: Bool { true }

        override var mouseDownCanMoveWindow: Bool { false }

        /// このビューがイベントを受けると、上に描かれているSwiftUIコンテンツ
        /// (行クリック・ボタン)にmouseDownが届かなくなるため、hitTest対象から外す。
        /// イベントはローカルモニタで監視するため、ビュー自身が受け取る必要はない
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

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

        /// イベントを観察して並び替え状態を進める(常にfalse=消費しない)
        private func consume(_ event: NSEvent) -> Bool {
            switch event.type {
            case .leftMouseDown:
                guard event.window === window else { return false }
                let point = convert(event.locationInWindow, from: nil)
                guard bounds.contains(point), let row = rowID(at: point) else { return false }
                pressedRowID = row
                pressPoint = point
                isReordering = false
            case .leftMouseDragged:
                guard let pressedRowID, let pressPoint else { return false }
                let point = convert(event.locationInWindow, from: nil)
                if !isReordering {
                    guard hypot(point.x - pressPoint.x, point.y - pressPoint.y) >= 4 else { return false }
                    isReordering = true
                    onBegin?(pressedRowID)
                }
                onUpdate?(point.y)
            case .leftMouseUp:
                defer {
                    pressedRowID = nil
                    pressPoint = nil
                    isReordering = false
                }
                guard isReordering else { return false }
                onEnd?(convert(event.locationInWindow, from: nil).y)
            default:
                break
            }
            return false
        }

        /// Y座標が行の帯に入っている行を返す(Xは領域全幅を許容)
        private func rowID(at point: CGPoint) -> String? {
            rowFrames.first { _, frame in
                point.y >= frame.minY && point.y < frame.maxY
            }?.key
        }
    }
}

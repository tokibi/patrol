import AppKit
import SwiftUI

/// 中央表示モード(SPEC「表示モード」)のパネル。Spotlight風に、呼び出し時点で
/// マウスのある画面の横中央・上辺=可視領域の上から1/4へ浮遊表示する。
/// 閉じる経路はキー喪失(パネル外クリック・他アプリへの切り替え)とESC。
/// パネルと中のPopoverViewは初回表示時に作って使い回す(スクロール位置等の
/// UI状態を保つ。MenuBarExtraのポップオーバーと同じ寿命感)。
@MainActor
final class CenteredPanelController: NSObject, NSWindowDelegate {
    private let controller: AppController
    private var panel: CenteredPanel?

    init(controller: AppController) {
        self.controller = controller
    }

    var isVisible: Bool { panel?.isVisible ?? false }

    func toggle() {
        if isVisible {
            close()
        } else {
            show()
        }
    }

    func close() {
        panel?.orderOut(nil)
    }

    /// メニューバーモードへ切り替えたときに呼ぶ。パネルごと破棄し、次の中央表示で
    /// 作り直す(ペイン幅などのUserDefaults由来の@Stateを最新値で初期化し直すため)
    func tearDown() {
        panel?.orderOut(nil)
        panel = nil
    }

    private func show() {
        let panel = self.panel ?? makePanel()
        self.panel = panel
        position(panel, size: panel.frame.size)
        // LSUIElementのアプリは非アクティブのままだとパネルにキーフォーカスが来ない
        NSApp.activate()
        panel.makeKeyAndOrderFront(nil)
    }

    // MARK: - NSWindowDelegate

    /// パネル外クリック・他アプリへの切り替えはキー喪失として一様に閉じる(Spotlightと同じ)
    func windowDidResignKey(_ notification: Notification) {
        close()
    }

    // MARK: - Panel construction

    private func makePanel() -> CenteredPanel {
        let hosting = NSHostingView(rootView: PanelRoot(controller: controller) { [weak self] size in
            self?.contentSizeChanged(size)
        })
        // 枠なしパネルなので角丸は自前で付ける(影はパネルが描く)
        hosting.wantsLayer = true
        hosting.layer?.cornerRadius = 12
        hosting.layer?.masksToBounds = true

        let panel = CenteredPanel(
            contentRect: NSRect(origin: .zero, size: hosting.fittingSize),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        panel.contentView = hosting
        panel.isFloatingPanel = true
        panel.level = .floating
        // どのSpace・フルスクリーンアプリの上にも出す
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        // 角丸の外側を透過させる(不透明背景はPopoverView自身が持つ)
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        // 閉じる判断はwindowDidResignKeyに一元化する(デフォルトtrueの自動隠しは使わない)
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.animationBehavior = .none
        panel.delegate = self
        panel.onCancel = { [weak self] in self?.close() }
        return panel
    }

    /// ペイン開閉・幅ドラッグでコンテンツ幅が変わったら、表示中の画面の横中央を
    /// 保ち直す。上辺は動かさない(SPEC)
    private func contentSizeChanged(_ size: CGSize) {
        guard let panel, panel.isVisible, size != .zero, panel.frame.size != size else { return }
        position(panel, size: size, keepTopEdge: true)
    }

    /// 配置: 横=画面可視領域の中央、縦=上辺が可視領域の上から1/4(Spotlight等の
    /// ランチャー標準の「やや上寄り」)。keepTopEdgeは幅変更時の再配置用で、
    /// 表示中の画面と上辺を保ったまま横中央だけ取り直す
    private func position(_ panel: NSPanel, size: CGSize, keepTopEdge: Bool = false) {
        let screen: NSScreen?
        if keepTopEdge {
            screen = panel.screen ?? NSScreen.main
        } else {
            let mouse = NSEvent.mouseLocation
            screen = NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main
        }
        guard let visible = screen?.visibleFrame else { return }
        let topY = keepTopEdge ? panel.frame.maxY : visible.maxY - visible.height / 4
        let origin = NSPoint(
            x: visible.midX - size.width / 2,
            // 低い画面でパネル下端がはみ出すときは下端で止める
            y: Swift.max(visible.minY, topY - size.height)
        )
        panel.setFrame(NSRect(origin: origin, size: size), display: true)
    }
}

/// パネルにホストするルート。PopoverViewのコンテンツサイズ変化を親へ通知する
/// (パネルはウィンドウ自身がサイズ追従しないため、自前でフレームを合わせる)。
private struct PanelRoot: View {
    let controller: AppController
    var onSizeChange: @MainActor (CGSize) -> Void

    var body: some View {
        PopoverView(controller: controller)
            .background(GeometryReader { geometry in
                Color.clear.preference(key: PanelContentSizeKey.self, value: geometry.size)
            })
            .onPreferenceChange(PanelContentSizeKey.self) { size in
                Task { @MainActor in onSizeChange(size) }
            }
    }
}

private struct PanelContentSizeKey: PreferenceKey {
    static let defaultValue: CGSize = .zero
    static func reduce(value: inout CGSize, nextValue: () -> CGSize) {
        value = nextValue()
    }
}

/// 枠なしでもキーになれるパネル。ESC(cancelOperation)はクロージャで親へ渡す。
/// セクション設定ダイアログ等がSwiftUIの.cancelActionでESCを先に消費した場合は
/// ここまで届かない(=ダイアログ優先が自然に成立する)。
final class CenteredPanel: NSPanel {
    var onCancel: (() -> Void)?

    override var canBecomeKey: Bool { true }

    override func cancelOperation(_ sender: Any?) {
        onCancel?()
    }
}

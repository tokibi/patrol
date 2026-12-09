import AppKit
import SwiftUI

/// アプリ唯一のウィンドウである浮遊パネル(SPEC「表示」)。Spotlight風に、
/// 呼び出し時点でマウスのある画面の横中央・上辺=可視領域の上から1/4へ表示する。
/// 閉じる経路はキー喪失(パネル外クリック・他アプリへの切り替え)とESC。
/// パネルと中のPanelViewは初回表示時に作って使い回す(スクロール位置等の
/// UI状態を保つ)。
@MainActor
final class CenteredPanelController: NSObject, NSWindowDelegate {
    private let controller: AppController
    private var panel: CenteredPanel?
    /// `runModal` の入れ子の深さ。0より大きい間はキー喪失でパネルを閉じない
    private var modalDepth = 0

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

    /// モーダルがキーを取得するとwindowDidResignKeyが呼ばれ、操作の途中でパネルが閉じてしまうため、
    /// ファイル選択パネルや確認アラートなど、キーを奪うモーダルを表示している間はパネルを開いたままにする。
    /// モーダルが閉じたらパネルへキーを戻す。nonactivatingPanelのためアプリが非アクティブな場合があり、
    /// モーダルを前面に表示するために先にアクティブ化を要求する(要求が拒否され得る点は `show()` を参照。
    /// 拒否された場合も、モーダル中はパネルを閉じないため、操作の途中でパネルが消えることはない)
    func runModal<T>(_ body: () -> T) -> T {
        modalDepth += 1
        NSApp.activate()
        defer {
            modalDepth -= 1
            if modalDepth == 0, isVisible {
                panel?.makeKeyAndOrderFront(nil)
            }
        }
        return body()
    }

    #if DEBUG
    /// 開発用: パネル内容を自己描画でPNG保存する(画面収録権限なしで見た目を検証するため)。
    /// 未表示なら何もしない
    func snapshotPanel(to path: String) {
        guard let view = panel?.contentView,
              let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
        view.cacheDisplay(in: view.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?
            .write(to: URL(fileURLWithPath: path))
    }
    #endif

    private func show() {
        let panel = self.panel ?? makePanel()
        self.panel = panel
        position(panel, size: panel.frame.size)
        // アプリはアクティブにしない(nonactivatingPanelがパネル単体でキーを取る)。
        // NSApp.activate()はcooperative activation(macOS 14+)で前面アプリが譲らないと
        // 拒否され、「キー扱いだが非アクティブ」の宙吊り状態になる。その状態で
        // パネル内をクリックするとAppKitが活性状態を整合し直す過程でdeactivateが
        // 届き、キー喪失→closeが誤発火する(2026-07-28の実測)
        panel.makeKeyAndOrderFront(nil)
    }

    // MARK: - NSWindowDelegate

    /// パネル外クリック・他アプリへの切り替えはキー喪失として一様に閉じる(Spotlightと同じ)
    func windowDidResignKey(_ notification: Notification) {
        guard modalDepth == 0 else { return }
        close()
    }

    // MARK: - Panel construction

    private func makePanel() -> CenteredPanel {
        let hosting = NSHostingView(rootView: PanelRoot(controller: controller) { [weak self] size in
            self?.contentSizeChanged(size)
        })
        // AppKitへのintrinsicContentSize供給(常時のideal size計測)を止める。
        // サイズはコンテンツがstateから自己決定し、onGeometryChange→setFrameで追従する。
        // 常時計測はLazyコンテンツと相性が悪く、フリーズの誘発条件の疑いが残るため
        // (docs/freeze-diagnostics.md の2026-07-23の事例)
        hosting.sizingOptions = []
        // 枠なしパネルなので角丸は自前で付ける(影はパネルが描く)
        hosting.wantsLayer = true
        hosting.layer?.cornerRadius = 12
        hosting.layer?.masksToBounds = true

        let panel = CenteredPanel(
            // sizingOptionsを空にするとfittingSizeが使えないため、初期サイズは
            // 保存済みペイン幅から導出する(表示後はonGeometryChangeが追従させる)
            contentRect: NSRect(origin: .zero, size: PanelView.initialPreferredSize()),
            // nonactivatingPanel: アプリをアクティブにせずパネル自身がキーフォーカスを
            // 取る(Spotlightと同じ)。キー入力はキーウィンドウに配送されるため
            // アプリが非アクティブでもテキスト入力・ESCは機能する
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.contentView = hosting
        panel.isFloatingPanel = true
        panel.level = .floating
        // どのSpace・フルスクリーンアプリの上にも出す
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        // 角丸の外側を透過させる(不透明背景はPanelView自身が持つ)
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
    /// 保ち直す。上辺は動かさない(SPEC)。
    /// 実測サイズはpositionと同じ丸めを先にかけてから比較する(丸め前の値で
    /// 比較すると設定済みフレームと一致せず、毎回setFrameし直してしまう)
    private func contentSizeChanged(_ size: CGSize) {
        let size = Self.integral(size)
        guard let panel, panel.isVisible, size != .zero, panel.frame.size != size else { return }
        position(panel, size: size, keepTopEdge: true)
    }

    /// 配置: 横=画面可視領域の中央、縦=上辺が可視領域の上から1/4(Spotlight等の
    /// ランチャー標準の「やや上寄り」)。keepTopEdgeは幅変更時の再配置用で、
    /// 表示中の画面と上辺を保ったまま横中央だけ取り直す
    private func position(_ panel: NSPanel, size: CGSize, keepTopEdge: Bool = false) {
        // フレームは整数ポイントに揃える。小数ピクセルのフレームはAppKitの
        // バッキング整列とSwiftUIレイアウトの丸め不一致を生み、LazyVStackの
        // 実体化が収束しないレイアウトループ(=フリーズ)の誘発条件になる
        // (docs/freeze-diagnostics.md)
        let size = Self.integral(size)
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
            x: (visible.midX - size.width / 2).rounded(),
            // 低い画面でパネル下端がはみ出すときは下端で止める
            y: Swift.max(visible.minY, (topY - size.height).rounded())
        )
        panel.setFrame(NSRect(origin: origin, size: size), display: true)
    }

    /// サイズの切り上げ丸め(切り捨てだとコンテンツ下端・右端が1px未満欠け得る)
    private static func integral(_ size: CGSize) -> CGSize {
        CGSize(width: ceil(size.width), height: ceil(size.height))
    }
}

/// パネルにホストするルート。PanelViewのコンテンツサイズ変化を親へ通知する
/// (パネルはウィンドウ自身がサイズ追従しないため、自前でフレームを合わせる)。
///
/// 計測はGeometryReader+PreferenceKeyではなくonGeometryChangeで行う。
/// ツリー全体を覆うPreferenceはLazyな子のフェーズ変化のたびに集約し直しになり、
/// 中央パネルでのみ起きるSwiftUI内部のレイアウトループ(=フリーズ)の誘発条件
/// と疑われるため(docs/freeze-diagnostics.md の2026-07-23の事例)
private struct PanelRoot: View {
    let controller: AppController
    var onSizeChange: @MainActor (CGSize) -> Void

    var body: some View {
        PanelView(controller: controller)
            .onGeometryChange(for: CGSize.self) { proxy in
                proxy.size
            } action: { size in
                // ウィンドウのsetFrameはビュー更新パスの外へ遅延させる(旧実装と同じ)
                Task { @MainActor in onSizeChange(size) }
            }
    }
}

/// 枠なしでもキーになれるパネル。ESC(cancelOperation)はクロージャで親へ渡す。
/// クエリ設定ダイアログ等がSwiftUIの.cancelActionでESCを先に消費した場合は
/// ここまで届かない(=ダイアログ優先が自然に成立する)。
final class CenteredPanel: NSPanel {
    var onCancel: (() -> Void)?

    override var canBecomeKey: Bool { true }

    override func cancelOperation(_ sender: Any?) {
        onCancel?()
    }
}

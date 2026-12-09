import AppKit

/// AppKitライフサイクルのエントリポイント。SwiftUIのSceneは使わない。
/// ウィンドウはCenteredPanelControllerの浮遊パネル1つのみで、
/// メニューバーアイコンはAppControllerがNSStatusItemとして直接保持する
/// (MenuBarExtraはプログラムからの開閉・クリック制御に公式APIがなく、
/// 回避策の温床だったため廃止した。SPEC「表示」)。
@main
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var controller: AppController?

    static func main() {
        // ログをファイルにリダイレクトした場合に即時に出力されるよう、行バッファリングにする
        setvbuf(stdout, nil, _IOLBF, 0)
        // @mainのエントリポイントはメインスレッドで呼ばれる
        MainActor.assumeIsolated {
            let app = NSApplication.shared
            let delegate = AppDelegate()
            // NSApplication.delegateはweak参照のため、run()の間ずっと保持する
            app.delegate = delegate
            withExtendedLifetime(delegate) {
                app.run()
            }
        }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // スクロールバーはこのアプリではオーバーレイ(スクロール中・ホバー時のみ表示)にする。
        // アプリケーションドメインへの書き込みはNSGlobalDomainの「常に表示」より優先される
        UserDefaults.standard.set("WhenScrolling", forKey: "AppleShowScrollBars")
        let controller = AppController()
        self.controller = controller
        controller.start()
    }
}

import SwiftUI
import Core

@main
struct GHMenubarApp: App {
    @State private var controller: AppController

    init() {
        // ログをファイルにリダイレクトしたとき即時に出るよう行バッファリングにする
        setvbuf(stdout, nil, _IOLBF, 0)
        // スクロールバーはこのアプリではオーバーレイ(スクロール中・ホバー時のみ表示)にする。
        // アプリケーションドメインへの書き込みはNSGlobalDomainの「常に表示」より優先される
        UserDefaults.standard.set("WhenScrolling", forKey: "AppleShowScrollBars")
        let controller = AppController()
        controller.start()
        _controller = State(initialValue: controller)
    }

    var body: some Scene {
        MenuBarExtra {
            PopoverView(controller: controller)
        } label: {
            MenuBarLabel(state: controller.state)
        }
        .menuBarExtraStyle(.window)
    }
}

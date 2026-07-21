import SwiftUI
import Core

@main
struct GHMenubarApp: App {
    @State private var controller: AppController
    /// 表示モード切替のたびに増やし、MenuBarExtraコンテンツの@State(ペイン幅等)を
    /// UserDefaultsの最新値から作り直す(中央パネル側での変更を反映する)
    @State private var menuBarContentGeneration = 0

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
                .id(menuBarContentGeneration)
                .onReceive(
                    NotificationCenter.default.publisher(for: AppController.displayModeChangedNotification)
                ) { _ in
                    menuBarContentGeneration += 1
                }
        } label: {
            MenuBarLabel(state: controller.state)
        }
        .menuBarExtraStyle(.window)
    }
}

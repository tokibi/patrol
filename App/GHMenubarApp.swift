import SwiftUI
import Core

@main
struct GHMenubarApp: App {
    @State private var controller: AppController

    init() {
        // ログをファイルにリダイレクトしたとき即時に出るよう行バッファリングにする
        setvbuf(stdout, nil, _IOLBF, 0)
        let controller = AppController()
        controller.start()
        _controller = State(initialValue: controller)
    }

    var body: some Scene {
        MenuBarExtra {
            PopoverView(state: controller.state)
        } label: {
            MenuBarLabel(state: controller.state)
        }
        .menuBarExtraStyle(.window)

        Settings {
            SettingsView()
        }
    }
}

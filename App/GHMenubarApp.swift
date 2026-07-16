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
            // Task 11でPopoverViewに差し替える暫定表示
            VStack(alignment: .leading, spacing: 8) {
                Text(statusLine)
                if let lastUpdated = controller.state.lastUpdated {
                    Text("最終更新: \(lastUpdated.formatted(date: .omitted, time: .standard))")
                        .foregroundStyle(.secondary)
                }
            }
            .padding()
        } label: {
            MenuBarLabel(state: controller.state)
        }
        .menuBarExtraStyle(.window)
    }

    private var statusLine: String {
        switch controller.state.status {
        case .settingUp: "起動中..."
        case .ok: "監視中"
        case .networkError: "ネットワークエラー"
        case .authError(let message): message
        case .rateLimited: "レート制限中"
        }
    }
}

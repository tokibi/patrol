import Core
import ServiceManagement
import SwiftUI

/// ポップオーバー内に埋め込む設定画面(サイズは親が決める)。
struct SettingsView: View {
    private enum Tab: Hashable {
        case general
        case sections
    }

    // タブ内容の構造が変わる(セクション編集のインライン切り替え)とTabView内部の
    // 選択状態がリセットされるため、明示的なselectionで保持する
    @State private var selectedTab: Tab = .general

    var body: some View {
        TabView(selection: $selectedTab) {
            GeneralSettingsView()
                .tabItem { Label("一般", systemImage: "gearshape") }
                .tag(Tab.general)
            SectionsSettingsView()
                .tabItem { Label("セクション", systemImage: "list.bullet.rectangle") }
                .tag(Tab.sections)
        }
        .padding(12)
    }
}

private struct GeneralSettingsView: View {
    @AppStorage(AppController.DefaultsKey.pollInterval)
    private var pollInterval: Double = 60
    @AppStorage(AppController.DefaultsKey.notifyNewNotification)
    private var notifyNewNotification = true
    @AppStorage(AppController.DefaultsKey.graphQLURL)
    private var graphQLURL = "https://api.github.com/graphql"
    @AppStorage(AppController.DefaultsKey.restBaseURL)
    private var restBaseURL = "https://api.github.com"

    @State private var launchAtLogin = SMAppService.mainApp.status == .enabled

    var body: some View {
        Form {
            Section {
                Picker("ポーリング間隔", selection: $pollInterval) {
                    Text("30秒").tag(30.0)
                    Text("1分").tag(60.0)
                    Text("5分").tag(300.0)
                }
                Toggle("ログイン時に自動起動", isOn: $launchAtLogin)
                    .onChange(of: launchAtLogin) { _, enabled in
                        updateLaunchAtLogin(enabled)
                    }
                Toggle("新着通知(GitHub Notifications)を通知", isOn: $notifyNewNotification)
            }
            Section {
                TextField("GraphQL URL", text: $graphQLURL)
                TextField("REST base URL", text: $restBaseURL)
            } header: {
                Text("APIエンドポイント")
            } footer: {
                Text("変更は次回起動で反映されます")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }

    private func updateLaunchAtLogin(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
        } catch {
            print("launch-at-login update failed: \(error.localizedDescription)")
            launchAtLogin = SMAppService.mainApp.status == .enabled
        }
    }
}

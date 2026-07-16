import Core
import ServiceManagement
import SwiftUI

struct SettingsView: View {
    @AppStorage(AppController.DefaultsKey.pollInterval)
    private var pollInterval: Double = 60
    @AppStorage(AppController.DefaultsKey.notifyReviewRequested)
    private var notifyReviewRequested = true
    @AppStorage(AppController.DefaultsKey.notifyCIFailure)
    private var notifyCIFailure = true
    @AppStorage(AppController.DefaultsKey.notifyReviewDecision)
    private var notifyReviewDecision = true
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
            }
            Section("通知") {
                Toggle("レビュー依頼", isOn: $notifyReviewRequested)
                Toggle("CI失敗・回復", isOn: $notifyCIFailure)
                Toggle("承認・要修正", isOn: $notifyReviewDecision)
                Toggle("新着通知", isOn: $notifyNewNotification)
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
        .frame(width: 400)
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

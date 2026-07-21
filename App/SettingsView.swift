import Core
import KeyboardShortcuts
import ServiceManagement
import SwiftUI

/// 一般設定。ポップオーバーの右ペインに埋め込む(セクション管理はサイドバーから)。
struct GeneralSettingsView: View {
    let controller: AppController

    @State private var launchAtLogin = SMAppService.mainApp.status == .enabled
    @State private var displayMode = DisplayMode.load()

    private let hostStore = HostStore()
    @State private var hosts: [GitHubHost] = []
    @State private var newHostname = ""
    /// 「ホストを追加」クリックで入力欄を出す(常設すると追加ボタンとの関係に気づきにくい)
    @State private var addingHost = false
    @FocusState private var hostFieldFocused: Bool

    var body: some View {
        Form {
            Section {
                Picker("表示位置", selection: $displayMode) {
                    Text("メニューバーに吸着").tag(DisplayMode.menuBar)
                    Text("画面中央").tag(DisplayMode.centered)
                }
                .onChange(of: displayMode) { _, mode in
                    mode.save()
                    controller.displayModeChanged()
                }
                Toggle("ログイン時に自動起動", isOn: $launchAtLogin)
                    .onChange(of: launchAtLogin) { _, enabled in
                        updateLaunchAtLogin(enabled)
                    }
                KeyboardShortcuts.Recorder("ポップオーバーの表示/非表示", name: .togglePopover)
            }
            // APIホストは1つのカードにまとめ、ホストごとの区切りは
            // サブ見出し(semiboldのホスト名)+設定行のインデントの階層で示す
            Section {
                ForEach($hosts) { $host in
                    hostRows($host)
                }
                addHostRow
            } header: {
                Text("APIホスト")
            } footer: {
                Text("追加したホストはセクションの編集画面で選べます。トークンは gh auth login --hostname <ホスト名> で取得してください")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        // 広いウィンドウでラベルとコントロールが離れすぎないよう、設定内容の幅に上限を設ける
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .onAppear { hosts = hostStore.load() }
        // 行内の間隔Picker・トグルの変更をまとめて永続化する(開いた直後のload代入では保存しない)
        .onChange(of: hosts) { _, newValue in
            guard newValue != hostStore.load() else { return }
            hostStore.save(newValue)
            applyHostsChange()
        }
    }

    /// ホスト1つ分の行グループ。ホスト名のサブ見出し行(semibold)+インデントした設定行で、
    /// 「APIホスト」カードの中にホストごとのまとまりを作る。
    @ViewBuilder
    private func hostRows(_ host: Binding<GitHubHost>) -> some View {
        HStack(spacing: 6) {
            Text(host.wrappedValue.hostname)
                .font(.system(size: 13, weight: .semibold))
            if host.wrappedValue.id == GitHubHost.dotCom.id {
                Text("デフォルト")
                    .font(.caption)
                    .foregroundStyle(.tertiary)
            }
            Spacer()
            if host.wrappedValue.id != GitHubHost.dotCom.id {
                Button {
                    removeHost(host.wrappedValue)
                } label: {
                    Image(systemName: "trash")
                        .font(.system(size: 12))
                }
                .buttonStyle(.borderless)
                .help("このホストを削除(参照中のセクションはエラー表示になります)")
            }
        }
        Group {
            Picker("ポーリング間隔", selection: host.pollInterval) {
                Text("30秒").tag(30.0)
                Text("1分").tag(60.0)
                Text("5分").tag(300.0)
            }
            Toggle("メニューバーに通知件数を含める", isOn: host.includeInBadge)
            Toggle("新着通知(GitHub Notifications)を通知", isOn: host.notifyOnNewNotification)
        }
        // ホスト名(primary/semibold)に対し設定項目はsecondary+インデントで従属を示す
        .foregroundStyle(.secondary)
        .padding(.leading, 16)
    }

    /// 追加行: 通常は「+ ホストを追加」だけを見せ、クリックで入力欄に切り替える。
    @ViewBuilder
    private var addHostRow: some View {
        if addingHost {
            HStack {
                // Form内のTextFieldはタイトルを左ラベルとして描くため、
                // ラベルを隠してプレースホルダー(prompt)で案内する
                TextField("ホスト名", text: $newHostname, prompt: Text("ホスト名(例: ghes.example.com)"))
                    .labelsHidden()
                    .focused($hostFieldFocused)
                    .onSubmit(addHost)
                    .onAppear { hostFieldFocused = true }
                Button("追加", action: addHost)
                    .disabled(normalizedNewHostname == nil)
                Button("キャンセル", action: cancelAddHost)
                    .keyboardShortcut(.cancelAction)
            }
        } else {
            Button {
                addingHost = true
            } label: {
                Label("ホストを追加", systemImage: "plus")
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.borderless)
        }
    }

    // MARK: - Hosts

    /// スキーム・パス・空白を取り除いたホスト名。不正・重複はnil(追加ボタンを無効化)。
    /// 文字集合の検証はCore側(`GitHubHost.isValidHostname`)に委ねる
    private var normalizedNewHostname: String? {
        var name = newHostname.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if let schemeRange = name.range(of: "://") {
            name = String(name[schemeRange.upperBound...])
        }
        name = name.split(separator: "/").first.map(String.init) ?? ""
        guard GitHubHost.isValidHostname(name),
              !hosts.contains(where: { $0.hostname == name }) else { return nil }
        return name
    }

    private func addHost() {
        guard let hostname = normalizedNewHostname else { return }
        // 保存はonChange(of: hosts)に一本化する(Picker・トグルの変更と同じ経路)
        hosts.append(GitHubHost(id: UUID(), hostname: hostname))
        newHostname = ""
        addingHost = false
    }

    private func cancelAddHost() {
        newHostname = ""
        addingHost = false
    }

    private func removeHost(_ host: GitHubHost) {
        guard host.id != GitHubHost.dotCom.id else { return }
        hosts.removeAll { $0.id == host.id }
    }

    /// サイドバーのホスト別表示へ即反映し、次のtickを待たずに取得し直す
    private func applyHostsChange() {
        controller.state.hosts = hostStore.load()
        controller.refreshNow()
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

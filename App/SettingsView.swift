import AppKit
import Core
import KeyboardShortcuts
import ServiceManagement
import SwiftUI
import UniformTypeIdentifiers

/// 一般設定。パネルの右ペインに埋め込む(クエリ・チャンネルの管理はサイドバーから)。
struct GeneralSettingsView: View {
    let controller: AppController

    @State private var launchAtLogin = SMAppService.mainApp.status == .enabled

    private let hostStore = HostStore()
    @State private var hosts: [GitHubHost] = []
    @State private var newHostname = ""
    /// 入力欄を常設すると追加ボタンとの関係に気づきにくいため、「ホストを追加」のクリックで入力欄を表示する
    @State private var addingHost = false
    @FocusState private var hostFieldFocused: Bool

    var body: some View {
        Form {
            Section {
                Toggle("ログイン時に自動起動", isOn: $launchAtLogin)
                    .onChange(of: launchAtLogin) { _, enabled in
                        updateLaunchAtLogin(enabled)
                    }
                KeyboardShortcuts.Recorder("パネルの表示/非表示", name: .togglePopover)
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
                Text("追加したホストはクエリの編集画面で選択できます。ホストを利用するには、gh auth login --hostname <ホスト名> でトークンを取得してください")
                    .font(.caption)
                    .foregroundStyle(Color.textSecondary)
            }
            Section {
                LabeledContent("設定ファイル(YAML)") {
                    HStack {
                        Button("書き出す…", action: exportSettings)
                        Button("読み込む…", action: importSettings)
                    }
                }
            } header: {
                Text("チャンネルとクエリ")
            } footer: {
                Text("チャンネルとクエリの設定をYAMLファイルに書き出し、バックアップや別のMacへの移行に利用できます。読み込むと現在のチャンネルとクエリはすべて置き換えられます(APIホストは保持され、ファイルで参照されている未登録のホストのみ追加されます)")
                    .font(.caption)
                    .foregroundStyle(Color.textSecondary)
            }
        }
        .formStyle(.grouped)
        // grouped Formの規定背景はカードのpanelBackgroundと別色で、上の見出し行との間に
        // 継ぎ目が出るため透過する(ダイアログのFormと同じ扱い。セクションのカード面は残る)
        .scrollContentBackground(.hidden)
        // 広いウィンドウでラベルとコントロールが離れすぎないよう、設定内容の幅に上限を設ける
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .onAppear {
            hosts = hostStore.load()
        }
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
                    .foregroundStyle(Color.textTertiary)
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
                .help("このホストを削除(参照中のクエリはエラー表示になります)")
            }
        }
        Group {
            Picker("ポーリング間隔", selection: host.pollInterval) {
                Text("30秒").tag(30.0)
                Text("1分").tag(60.0)
                Text("5分").tag(300.0)
            }
        }
        // ホスト名(primary/semibold)に対し設定項目はsecondary+インデントで従属を示す
        .foregroundStyle(Color.textSecondary)
        .padding(.leading, 16)
    }

    /// 追加行: 通常は「+ ホストを追加」のみを表示し、クリックで入力欄に切り替える。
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
                    .foregroundStyle(Color.textSecondary)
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

    // MARK: - Settings file

    private static let yamlTypes = ["yaml", "yml"].compactMap { UTType(filenameExtension: $0) }

    private func exportSettings() {
        let text: String
        do {
            text = try controller.exportSettingsFile()
        } catch {
            showAlert("設定を書き出せません", message: error.localizedDescription)
            return
        }
        controller.runModalKeepingPanel {
            let panel = NSSavePanel()
            panel.allowedContentTypes = Self.yamlTypes
            panel.nameFieldStringValue = "patrol-settings.yaml"
            panel.canCreateDirectories = true
            guard panel.runModal() == .OK, let url = panel.url else { return }
            do {
                try text.write(to: url, atomically: true, encoding: .utf8)
            } catch {
                showAlert("ファイルを保存できませんでした", message: error.localizedDescription)
            }
        }
    }

    /// YAMLファイルを検証し、確認を経てチャンネルとクエリを置き換える。
    /// 検証を通過するまでは何も保存しない
    private func importSettings() {
        let url: URL? = controller.runModalKeepingPanel {
            let panel = NSOpenPanel()
            panel.allowedContentTypes = Self.yamlTypes
            panel.allowsMultipleSelection = false
            panel.canChooseDirectories = false
            return panel.runModal() == .OK ? panel.url : nil
        }
        guard let url else { return }
        let imported: ImportedSettings
        do {
            imported = try controller.decodeSettingsFile(String(contentsOf: url, encoding: .utf8))
        } catch {
            showAlert("設定ファイルを読み込めません", message: error.localizedDescription)
            return
        }

        var message = "現在のチャンネルとクエリを、ファイル内のチャンネル\(imported.channels.count)件とクエリ\(imported.queries.count)件で置き換えます。この操作は取り消せません。"
        if !imported.addedHosts.isEmpty {
            let hostnames = imported.addedHosts.map(\.hostname).joined(separator: "、")
            message += "\n\n次のホストが追加されます: \(hostnames)\n追加されたホストを利用するには、gh auth login --hostname <ホスト名> でトークンを取得してください。"
        }
        guard showAlert("設定を置き換えますか?", message: message, buttons: ["置き換える", "キャンセル"]) == .alertFirstButtonReturn else {
            return
        }
        controller.applyImportedSettings(imported)
        // 追加されたホストを一覧へ反映する(onChange(of: hosts)はストアと同じ値なら保存しない)
        hosts = hostStore.load()
    }

    /// アラートを表示し、押されたボタンを返す(1番目のボタンが `.alertFirstButtonReturn`)。
    /// NSAlertがESCを自動で割り当てるのはタイトルが「Cancel」のボタンのみのため、
    /// ボタンが複数ある場合は最後のボタン(キャンセル)にESCを割り当てる
    @discardableResult
    private func showAlert(_ title: String, message: String, buttons: [String] = ["OK"]) -> NSApplication.ModalResponse {
        controller.runModalKeepingPanel {
            let alert = NSAlert()
            alert.messageText = title
            alert.informativeText = message
            for button in buttons {
                alert.addButton(withTitle: button)
            }
            if buttons.count > 1 {
                alert.buttons.last?.keyEquivalent = "\u{1b}"
            }
            return alert.runModal()
        }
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

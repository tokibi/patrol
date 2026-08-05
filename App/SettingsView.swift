import Core
import KeyboardShortcuts
import ServiceManagement
import SwiftUI

/// 一般設定。ポップオーバーの右ペインに埋め込む(クエリ管理はサイドバーから)。
struct GeneralSettingsView: View {
    let controller: AppController

    @State private var launchAtLogin = SMAppService.mainApp.status == .enabled

    private let hostStore = HostStore()
    @State private var hosts: [GitHubHost] = []
    @State private var newHostname = ""
    /// 「ホストを追加」クリックで入力欄を出す(常設すると追加ボタンとの関係に気づきにくい)
    @State private var addingHost = false
    @FocusState private var hostFieldFocused: Bool

    private let channelStore = ChannelConfigStore()
    @State private var channels: [ChannelConfig] = []
    /// 設定行を展開中のチャンネル(行の編集ボタンでトグル)
    @State private var editingChannelID: UUID?

    var body: some View {
        Form {
            Section {
                Toggle("ログイン時に自動起動", isOn: $launchAtLogin)
                    .onChange(of: launchAtLogin) { _, enabled in
                        updateLaunchAtLogin(enabled)
                    }
                KeyboardShortcuts.Recorder("パネルの表示/非表示", name: .togglePopover)
            }
            // チャンネル: メニューバー表示とmacOS通知の出口。APIホストと同じ
            // サブ見出し+インデント行の階層で、編集中のチャンネルだけ設定行を展開する
            Section {
                ForEach($channels) { $channel in
                    channelRows($channel)
                }
                addChannelRow
            } header: {
                Text("チャンネル")
            } footer: {
                Text("メニューバー表示とmacOS通知の単位です。クエリの編集画面で所属チャンネルを選べます。並び順がメニューバーの表示順になります")
                    .font(.caption)
                    .foregroundStyle(Color.textSecondary)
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
                Text("追加したホストはクエリの編集画面で選べます。トークンは gh auth login --hostname <ホスト名> で取得してください")
                    .font(.caption)
                    .foregroundStyle(Color.textSecondary)
            }
        }
        .formStyle(.grouped)
        // 広いウィンドウでラベルとコントロールが離れすぎないよう、設定内容の幅に上限を設ける
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .onAppear {
            hosts = hostStore.load()
            channels = channelStore.load()
        }
        // 行内の間隔Picker・トグルの変更をまとめて永続化する(開いた直後のload代入では保存しない)
        .onChange(of: hosts) { _, newValue in
            guard newValue != hostStore.load() else { return }
            hostStore.save(newValue)
            applyHostsChange()
        }
        .onChange(of: channels) { _, newValue in
            guard newValue != channelStore.load() else { return }
            channelStore.save(newValue)
            // メニューバーのセグメントへ即反映する(取得内容は変わらないのでtickは起こさない)
            controller.reloadChannels()
        }
    }

    // MARK: - Channels

    /// チャンネル1つ分の行グループ。見出し行(アイコン+名前+操作ボタン)+
    /// 編集中のみ展開するインデントした設定行。
    @ViewBuilder
    private func channelRows(_ channel: Binding<ChannelConfig>) -> some View {
        let value = channel.wrappedValue
        let isDefault = value.id == ChannelConfig.defaultChannel.id
        HStack(spacing: 6) {
            Image(systemName: value.symbolName)
                .font(.system(size: 12))
                .frame(width: 18)
            Text(value.name)
                .font(.system(size: 13, weight: .semibold))
            if isDefault {
                Text("デフォルト")
                    .font(.caption)
                    .foregroundStyle(Color.textTertiary)
            }
            if !value.showsInMenuBar {
                Text("通知のみ")
                    .font(.caption)
                    .foregroundStyle(Color.textTertiary)
            }
            Spacer()
            moveChannelButtons(value)
            Button {
                editingChannelID = editingChannelID == value.id ? nil : value.id
            } label: {
                Image(systemName: "pencil")
                    .font(.system(size: 12))
            }
            .buttonStyle(.borderless)
            .help("このチャンネルを編集")
            if !isDefault {
                Button {
                    removeChannel(value)
                } label: {
                    Image(systemName: "trash")
                        .font(.system(size: 12))
                }
                .buttonStyle(.borderless)
                .disabled(isLastVisibleChannel(value))
                .help("このチャンネルを削除(所属クエリは未所属になります)")
            }
        }
        if editingChannelID == value.id {
            Group {
                ChannelSettingsFields(
                    channel: channel,
                    isLastVisibleChannel: isLastVisibleChannel(value)
                )
            }
            .foregroundStyle(Color.textSecondary)
            .padding(.leading, 16)
        }
    }

    /// 並び替え(メニューバーのセグメント順)。ドラッグはFormで安定しないため上下ボタンにする
    @ViewBuilder
    private func moveChannelButtons(_ channel: ChannelConfig) -> some View {
        if channels.count > 1, let index = channels.firstIndex(where: { $0.id == channel.id }) {
            Button {
                channels.swapAt(index, index - 1)
            } label: {
                Image(systemName: "chevron.up")
                    .font(.system(size: 10))
            }
            .buttonStyle(.borderless)
            .disabled(index == 0)
            .help("上へ(メニューバーの表示順)")
            Button {
                channels.swapAt(index, index + 1)
            } label: {
                Image(systemName: "chevron.down")
                    .font(.system(size: 10))
            }
            .buttonStyle(.borderless)
            .disabled(index == channels.count - 1)
            .help("下へ")
        }
    }

    private var addChannelRow: some View {
        Button {
            let new = ChannelConfig(id: UUID(), name: "新しいチャンネル")
            channels.append(new)
            editingChannelID = new.id
        } label: {
            Label("チャンネルを追加", systemImage: "plus")
                .foregroundStyle(Color.textSecondary)
        }
        .buttonStyle(.borderless)
    }

    /// 表示オンが最後の1つのチャンネルか(表示オフ・削除を塞ぐ。不変条件はstore側でも正規化される)
    private func isLastVisibleChannel(_ channel: ChannelConfig) -> Bool {
        channel.showsInMenuBar && channels.filter(\.showsInMenuBar).count == 1
    }

    private func removeChannel(_ channel: ChannelConfig) {
        guard channel.id != ChannelConfig.defaultChannel.id,
              !isLastVisibleChannel(channel) else { return }
        channels.removeAll { $0.id == channel.id }
        if editingChannelID == channel.id {
            editingChannelID = nil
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

/// チャンネル1件分の設定項目(名前・アイコン・メニューバー表示・通知)。
/// 設定画面の展開行とサイドバー⚙のダイアログで共用する(項目の増減が片方に漏れないように)。
struct ChannelSettingsFields: View {
    @Binding var channel: ChannelConfig
    /// 表示オンが最後の1チャンネルか(メニューバー表示のオフを塞ぐ。不変条件はstore側でも正規化される)
    let isLastVisibleChannel: Bool

    var body: some View {
        TextField("名前", text: $channel.name)
        LabeledContent("アイコン") {
            SymbolPalettePicker(selection: $channel.symbolName)
        }
        Toggle("メニューバーに表示", isOn: $channel.showsInMenuBar)
            .disabled(isLastVisibleChannel)
        Toggle("新しくマッチしたら通知", isOn: $channel.notifyOnNewMatch)
        Toggle("チェック失敗・回復で通知", isOn: $channel.notifyOnCIChange)
        Toggle("承認・要修正で通知", isOn: $channel.notifyOnReviewDecision)
        Toggle("新しいコメントで通知", isOn: $channel.notifyOnNewComment)
    }
}

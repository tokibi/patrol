import Core
import SwiftUI

/// 1セクションの編集。条件はフォーム/詳細(クエリ直書き)の2モード。
/// シートではなくインラインで表示する(MenuBarExtraのウィンドウ内でシートを閉じると
/// ポップオーバーごと閉じてしまうため)。
struct SectionEditorView: View {
    @Binding var section: SectionConfig
    /// 完了時に呼ばれる(親が一覧へ戻す)
    var onDone: () -> Void
    /// 削除時に呼ばれる(nilなら削除ボタンを出さない)
    var onDelete: (() -> Void)?

    private let hostStore = HostStore()
    @State private var hosts: [GitHubHost] = []
    private let channelStore = ChannelConfigStore()
    @State private var channels: [ChannelConfig] = []
    @State private var confirmingDelete = false
    @State private var useForm = true
    /// フォームに切り替えようとしてパースに失敗したときの説明表示
    @State private var showsFormUnavailableHint = false
    @State private var form = SectionQueryForm()
    @State private var includeLabelsText = ""
    @State private var excludeLabelsText = ""

    var body: some View {
        VStack(spacing: 0) {
            Form {
                Section {
                    TextField("名前", text: $section.name)
                    LabeledContent("アイコン") {
                        SymbolPalettePicker(selection: $section.symbolName)
                    }
                    // ホストが1つ(github.comのみ)なら選択の余地がないので出さない
                    if hosts.count > 1 {
                        Picker("ホスト", selection: $section.hostID) {
                            ForEach(hosts) { host in
                                Text(host.hostname)
                                    .tag(host.id == GitHubHost.dotCom.id ? UUID?.none : UUID?.some(host.id))
                            }
                        }
                    }
                    Picker("チャンネル", selection: $section.channelID) {
                        Text("なし(表示のみ)").tag(UUID?.none)
                        ForEach(channels) { channel in
                            Text(channel.name).tag(UUID?.some(channel.id))
                        }
                    }
                    Picker("条件", selection: $useForm) {
                        Text("フォーム").tag(true)
                        Text("詳細(クエリ)").tag(false)
                    }
                    .pickerStyle(.segmented)
                }
                if useForm {
                    Section {
                        Picker("種別", selection: $form.kind) {
                            Text("Pull Request").tag(SectionQueryForm.Kind.pullRequest)
                            Text("Issue").tag(SectionQueryForm.Kind.issue)
                        }
                        Picker("対象", selection: $form.involvement) {
                            Text("レビュー依頼されている").tag(SectionQueryForm.Involvement?.some(.reviewRequested))
                            Text("自分が作成した").tag(SectionQueryForm.Involvement?.some(.authored))
                            Text("アサインされている").tag(SectionQueryForm.Involvement?.some(.assigned))
                            Text("メンションされている").tag(SectionQueryForm.Involvement?.some(.mentioned))
                            Text("指定なし").tag(SectionQueryForm.Involvement?.none)
                        }
                        TextField("ラベル(カンマ区切り)", text: $includeLabelsText)
                        TextField("除外ラベル(カンマ区切り)", text: $excludeLabelsText)
                        TextField("リポジトリ(owner/name または org:name)", text: $form.repo)
                    } footer: {
                        Text(section.query)
                            .font(.system(size: 11, design: .monospaced))
                            .foregroundStyle(.secondary)
                    }
                } else {
                    Section {
                        TextField("クエリ", text: $section.query)
                            .font(.system(size: 12, design: .monospaced))
                    } footer: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("GitHubの検索構文が使えます(例: is:open is:pr review-requested:@me label:need_review)")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            if showsFormUnavailableHint {
                                Text("このクエリはフォームで表現できないため、詳細モードでのみ編集できます")
                                    .font(.caption)
                                    .foregroundStyle(.orange)
                            }
                        }
                    }
                }
                Section {
                    Toggle("ポップオーバーの一覧に表示", isOn: $section.isVisible)
                }
            }
            .formStyle(.grouped)

            HStack {
                if let onDelete {
                    // 誤操作防止の2段階確認(confirmationDialogはMenuBarExtraウィンドウで不安定)
                    Button(confirmingDelete ? "本当に削除する" : "削除...", role: .destructive) {
                        if confirmingDelete {
                            onDelete()
                        } else {
                            confirmingDelete = true
                        }
                    }
                    .foregroundStyle(.red)
                }
                Spacer()
                Button("完了") { onDone() }
                    .keyboardShortcut(.defaultAction)
            }
            .padding(12)
        }
        .onAppear {
            hosts = hostStore.load()
            channels = channelStore.load()
            loadFormFromQuery()
        }
        .onChange(of: form) { _, _ in
            if useForm {
                section.query = form.buildQuery()
            }
        }
        .onChange(of: includeLabelsText) { _, text in
            form.includeLabels = parseLabels(text)
        }
        .onChange(of: excludeLabelsText) { _, text in
            form.excludeLabels = parseLabels(text)
        }
        .onChange(of: useForm) { _, nowForm in
            if nowForm {
                // 詳細→フォーム: パースできないクエリはフォームで表現できないので詳細に留める
                if SectionQueryForm(parsing: section.query) != nil {
                    loadFormFromQuery()
                    showsFormUnavailableHint = false
                } else {
                    useForm = false
                    showsFormUnavailableHint = true
                }
            }
        }
        .onChange(of: section.query) { _, _ in
            if !useForm {
                showsFormUnavailableHint = false
            }
        }
    }

    private func loadFormFromQuery() {
        if let parsed = SectionQueryForm(parsing: section.query) {
            form = parsed
            includeLabelsText = parsed.includeLabels.joined(separator: ", ")
            excludeLabelsText = parsed.excludeLabels.joined(separator: ", ")
            useForm = true
        } else {
            useForm = false
        }
    }

    private func parseLabels(_ text: String) -> [String] {
        text.split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
    }
}

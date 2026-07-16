import Core
import SwiftUI

/// セクション一覧(並び替え・追加・削除)。変更は即UserDefaultsに保存され、次のtickから反映される。
struct SectionsSettingsView: View {
    @State private var sections: [SectionConfig] = []
    @State private var editingIndex: Int?

    private let store = SectionConfigStore()

    var body: some View {
        Group {
            if let index = editingIndex, sections.indices.contains(index) {
                editorScreen(index: index)
            } else {
                listScreen
            }
        }
        .onAppear { sections = store.load() }
        .onChange(of: sections) { _, newValue in store.save(newValue) }
    }

    private func editorScreen(index: Int) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Button {
                editingIndex = nil
            } label: {
                Label("セクション一覧に戻る", systemImage: "chevron.left")
                    .font(.system(size: 11))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            SectionEditorView(section: $sections[index]) {
                editingIndex = nil
            }
        }
    }

    private var listScreen: some View {
        VStack(alignment: .leading, spacing: 8) {
            List {
                ForEach(Array(sections.enumerated()), id: \.element.id) { index, section in
                    HStack(spacing: 8) {
                        Image(systemName: section.symbolName)
                            .foregroundStyle(.secondary)
                            .frame(width: 20)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(section.name)
                                .font(.system(size: 13, weight: .medium))
                            Text(section.query)
                                .font(.system(size: 11))
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                        Spacer()
                        if section.includeInBadge {
                            Image(systemName: "number.square")
                                .foregroundStyle(.secondary)
                                .help("メニューバーの件数に含む")
                        }
                        Button("編集") {
                            editingIndex = index
                        }
                        .controlSize(.small)
                    }
                    .padding(.vertical, 2)
                    .contextMenu {
                        Button("上へ移動") {
                            sections.move(fromOffsets: IndexSet(integer: index), toOffset: index - 1)
                        }
                        .disabled(index == 0)
                        Button("下へ移動") {
                            sections.move(fromOffsets: IndexSet(integer: index), toOffset: index + 2)
                        }
                        .disabled(index == sections.count - 1)
                        Divider()
                        Button("削除", role: .destructive) {
                            sections.remove(at: index)
                        }
                    }
                }
                .onMove { sections.move(fromOffsets: $0, toOffset: $1) }
                .onDelete { sections.remove(atOffsets: $0) }
            }
            .frame(minHeight: 220)

            HStack {
                Button {
                    sections.append(
                        SectionConfig(
                            id: UUID(),
                            name: "新しいセクション",
                            query: SectionQueryForm().buildQuery(),
                            notifyOnNewMatch: true,
                            notifyOnCIChange: false,
                            notifyOnReviewDecision: false,
                            includeInBadge: false
                        )
                    )
                    editingIndex = sections.count - 1
                } label: {
                    Label("追加", systemImage: "plus")
                }
                .disabled(sections.count >= SectionConfig.maxSections)

                Spacer()
                Text("変更は次回のポーリングから反映されます")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 4)
        }
        .padding(12)
    }
}

/// 1セクションの編集。条件はフォーム/詳細(クエリ直書き)の2モード。
/// シートではなくインラインで表示する(MenuBarExtraのウィンドウ内でシートを閉じると
/// ポップオーバーごと閉じてしまうため)。
struct SectionEditorView: View {
    @Binding var section: SectionConfig
    /// 完了時に呼ばれる(親が一覧へ戻す)
    var onDone: () -> Void

    @State private var useForm = true
    @State private var form = SectionQueryForm()
    @State private var includeLabelsText = ""
    @State private var excludeLabelsText = ""

    var body: some View {
        VStack(spacing: 0) {
            Form {
                Section {
                    TextField("名前", text: $section.name)
                    LabeledContent("アイコン") {
                        LazyVGrid(
                            columns: Array(repeating: GridItem(.fixed(30), spacing: 4), count: 8),
                            alignment: .leading,
                            spacing: 4
                        ) {
                            ForEach(Self.symbolPalette, id: \.self) { symbol in
                                Button {
                                    section.symbolName = symbol
                                } label: {
                                    Image(systemName: symbol)
                                        .font(.system(size: 13))
                                        .frame(width: 28, height: 28)
                                        .background(
                                            section.symbolName == symbol
                                                ? Color.accentColor.opacity(0.25)
                                                : Color.clear,
                                            in: RoundedRectangle(cornerRadius: 6)
                                        )
                                }
                                .buttonStyle(.plain)
                                .help(symbol)
                            }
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
                            Text("レビュー依頼されている").tag(SectionQueryForm.Involvement.reviewRequested)
                            Text("自分が作成した").tag(SectionQueryForm.Involvement.authored)
                            Text("アサインされている").tag(SectionQueryForm.Involvement.assigned)
                            Text("メンションされている").tag(SectionQueryForm.Involvement.mentioned)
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
                        Text("GitHubの検索構文が使えます(例: is:open is:pr review-requested:@me label:need_review)")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                Section("通知") {
                    Toggle("新しくマッチしたら通知", isOn: $section.notifyOnNewMatch)
                    Toggle("CI失敗・回復で通知", isOn: $section.notifyOnCIChange)
                    Toggle("承認・要修正で通知", isOn: $section.notifyOnReviewDecision)
                }
                Section {
                    Toggle("メニューバーの件数に含める", isOn: $section.includeInBadge)
                    Toggle("ポップオーバーの一覧に表示", isOn: $section.isVisible)
                }
            }
            .formStyle(.grouped)

            HStack {
                Spacer()
                Button("完了") { onDone() }
                    .keyboardShortcut(.defaultAction)
            }
            .padding(12)
        }
        .onAppear(perform: loadFormFromQuery)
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
                } else {
                    useForm = false
                }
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

    /// メニューバーでも判別しやすい、塗りの少ないシンプルなSF Symbolに絞ったパレット
    private static let symbolPalette = [
        "tray.full", "eye", "paperplane", "smallcircle.filled.circle",
        "checkmark.circle", "exclamationmark.circle", "flag", "star",
        "tag", "bookmark", "bolt", "flame",
        "person.2", "bubble.left", "shippingbox", "hammer",
    ]
}

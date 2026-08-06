import Core
import SwiftUI

/// 1クエリの編集。条件はフォーム/詳細(検索式直書き)の2モード。
/// シートではなくインラインで表示する(枠なしパネル内のシートは閉じたときに
/// パネルごと落ちる挙動が過去にあり、モーダルダイアログを自前描画している)。
struct QueryEditorView: View {
    @Binding var query: QueryConfig
    /// 完了時に呼ばれる(親が一覧へ戻す)
    var onDone: () -> Void
    /// 削除時に呼ばれる(nilなら削除ボタンを出さない)
    var onDelete: (() -> Void)?

    private let hostStore = HostStore()
    @State private var hosts: [GitHubHost] = []
    private let channelStore = ChannelConfigStore()
    @State private var channels: [ChannelConfig] = []
    @State private var useForm = true
    /// フォームに切り替えようとしてパースに失敗したときの説明表示
    @State private var showsFormUnavailableHint = false
    /// 条件見出しのモード切替リンクのホバー(下線表示用)
    @State private var modeSwitchHovered = false
    @State private var form = QueryForm()
    @State private var includeLabelsText = ""
    @State private var excludeLabelsText = ""

    var body: some View {
        VStack(spacing: 0) {
            Form {
                // クエリの属性(名前・取得元・所属・表示)。条件と分けて一定にする
                Section {
                    TextField("名前", text: $query.name)
                    // ホストが1つ(github.comのみ)なら選択の余地がないので出さない
                    if hosts.count > 1 {
                        Picker("ホスト", selection: $query.hostID) {
                            ForEach(hosts) { host in
                                Text(host.hostname)
                                    .tag(host.id == GitHubHost.dotCom.id ? UUID?.none : UUID?.some(host.id))
                            }
                        }
                    }
                    Picker("チャンネル", selection: $query.channelID) {
                        ForEach(channels) { channel in
                            Text(channel.name).tag(channel.id)
                        }
                    }
                    Toggle("一覧に表示", isOn: $query.isVisible)
                }
                // 条件。フォーム/検索式のモード切替はメタ操作なので、セグメントで面と彩度を
                // 取らせず見出しの端の小さなリンクに降格する(色はダイアログの主ボタンにだけ残す)
                Section {
                    if useForm {
                        Picker("種別", selection: $form.kind) {
                            Text("Pull Request").tag(QueryForm.Kind.pullRequest)
                            Text("Issue").tag(QueryForm.Kind.issue)
                        }
                        Picker("対象", selection: $form.involvement) {
                            Text("レビュー依頼されている").tag(QueryForm.Involvement?.some(.reviewRequested))
                            Text("自分が作成した").tag(QueryForm.Involvement?.some(.authored))
                            Text("アサインされている").tag(QueryForm.Involvement?.some(.assigned))
                            Text("メンションされている").tag(QueryForm.Involvement?.some(.mentioned))
                            Text("指定なし").tag(QueryForm.Involvement?.none)
                        }
                        // 書式のヒントはラベルではなくプレースホルダに置く(ラベルは1語で
                        // 走査できる長さを保ち、ヒントは空欄のときだけ現れる)
                        TextField("ラベル", text: $includeLabelsText, prompt: Text("カンマ区切り(例: bug, need_review)"))
                        TextField("除外ラベル", text: $excludeLabelsText, prompt: Text("カンマ区切り"))
                        TextField("リポジトリ", text: $form.repo, prompt: Text("owner/name または org:name"))
                    } else {
                        TextField("検索式", text: $query.searchQuery)
                            .font(.system(size: 12, design: .monospaced))
                    }
                } header: {
                    HStack {
                        Text("条件")
                        Spacer()
                        // TitleLinkと同じホバー言語(下線+ポインタ)で「押せる」を示す。
                        // 色は灯さない(主ボタン以外はグレーに沈めるダイアログの原則)
                        Button {
                            useForm.toggle()
                        } label: {
                            Text(useForm ? "検索式を直接編集" : "フォームで編集")
                                .underline(modeSwitchHovered)
                        }
                        .buttonStyle(.plain)
                        .onHover { hovering in
                            modeSwitchHovered = hovering
                            if hovering {
                                NSCursor.pointingHand.push()
                            } else {
                                NSCursor.pop()
                            }
                        }
                    }
                } footer: {
                    if !useForm {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("GitHubの検索構文が使えます(例: is:open is:pr review-requested:@me label:need_review)")
                                .font(.caption)
                                .foregroundStyle(Color.textSecondary)
                            if showsFormUnavailableHint {
                                Text("この検索式はフォームで表現できないため、詳細モードでのみ編集できます")
                                    .font(.caption)
                                    .foregroundStyle(Color.caution)
                            }
                        }
                    }
                }
            }
            .formStyle(.grouped)
            // grouped Formの規定背景はpanelBackgroundと別色で、ダイアログのヘッダ・フッタ
            // だけ沈んで見える継ぎ目になるため透過する(セクションのカード面は残る)
            .scrollContentBackground(.hidden)

            if useForm {
                // 組み上がった検索式 = このダイアログの成果物。フォームのスクロールに
                // 沈まないよう外に出し、フッタ直上に固定する(どの項目を触っていても
                // 結果が見える)。面はチップの言語(chipFill)
                Text(query.searchQuery)
                    .font(.system(size: 11, design: .monospaced))
                    .foregroundStyle(Color.textSecondary)
                    .lineLimit(2)
                    .help(query.searchQuery)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 6)
                    .background(Color.chipFill, in: RoundedRectangle(cornerRadius: Radius.inline))
                    // grouped Formのセクションカードと左右端を揃える
                    .padding(.horizontal, 20)
            }
            HStack {
                if let onDelete {
                    DeleteConfirmButton(help: "このクエリを削除", onConfirm: onDelete)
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
                query.searchQuery = form.buildQuery()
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
                // 詳細→フォーム: パースできない検索式はフォームで表現できないので詳細に留める
                if QueryForm(parsing: query.searchQuery) != nil {
                    loadFormFromQuery()
                    showsFormUnavailableHint = false
                } else {
                    useForm = false
                    showsFormUnavailableHint = true
                }
            }
        }
        .onChange(of: query.searchQuery) { _, _ in
            if !useForm {
                showsFormUnavailableHint = false
            }
        }
    }

    private func loadFormFromQuery() {
        if let parsed = QueryForm(parsing: query.searchQuery) {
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

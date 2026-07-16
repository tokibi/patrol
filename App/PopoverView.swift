import SwiftUI
import Core

/// デザイン方針: 「色は行動が必要なものにだけ灯る」
/// - 彩色は 失敗CI(赤) / 要修正(橙) / 承認(緑リング) のみ。成功・保留は灰色に沈める
/// - タイプスケール(基準14・比率1.2): コンテンツ主役14/medium(タイトル・サイドバー名)、
///   副13(抜粋・構造見出しはsemibold)、注釈12(メタ・件数・チップ)
/// - 階層はウェイトと不透明度で作る。列ヘッダはスクロール外の固定ゾーンに件数と警告を集約する
struct PopoverView: View {
    let controller: AppController

    private var state: AppState { controller.state }

    enum Screen: Equatable {
        case main
        case settings
    }

    @State private var screen: Screen = .main
    @State private var editingSectionID: UUID?
    @State private var collapsedSectionIDs: Set<String> = Set(
        UserDefaults.standard.stringArray(forKey: AppController.DefaultsKey.collapsedSections) ?? []
    )
    @State private var dropTargetID: String?
    @State private var expandedNotificationIDs: Set<String> = []
    @State private var notificationsPaneVisible: Bool =
        UserDefaults.standard.object(forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true

    var body: some View {
        ZStack {
            VStack(alignment: .leading, spacing: 0) {
                if screen == .main, let banner = statusBanner {
                    banner
                    Divider()
                }
                HStack(alignment: .top, spacing: 0) {
                    sidebar
                    Divider()
                    if screen == .settings {
                        settingsPane
                    } else {
                        workColumn
                        if notificationsPaneVisible {
                            Divider()
                            notificationColumn
                        }
                        Divider()
                        notificationRail
                    }
                }
                // MenuBarExtra(.window)ではScrollViewの理想高さが0になるため固定高さが必要
                .frame(height: 600)
            }
            if let sectionID = editingSectionID {
                editorDialog(sectionID)
            }
            // フッタ廃止後も⌘Qで終了できるようにする(見えないボタン)
            Button("") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q", modifiers: .command)
                .opacity(0)
                .frame(width: 0, height: 0)
                .accessibilityHidden(true)
        }
        .frame(width: 1024)
        // MenuBarExtraのデフォルトは壁紙が透けるマテリアル。不透明にして読みやすさを優先する
        .background(Color(nsColor: .windowBackgroundColor))
    }

    // MARK: - Section editor dialog(同一ウィンドウ内のモーダル。シートはポップオーバーを閉じてしまう)

    private func openEditor(_ id: UUID) {
        withAnimation(.easeOut(duration: 0.15)) {
            editingSectionID = id
        }
    }

    private func closeEditor() {
        withAnimation(.easeOut(duration: 0.15)) {
            editingSectionID = nil
        }
        state.configs = SectionConfigStore().load()
        // クエリ変更・新規セクションのアイテムを次のtickを待たずに取得する
        controller.refreshNow()
    }

    private func editorDialog(_ sectionID: UUID) -> some View {
        ZStack {
            Color.black.opacity(0.25)
                .contentShape(Rectangle())
                .onTapGesture { closeEditor() }
            VStack(spacing: 0) {
                HStack {
                    Text("セクション設定")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.secondary)
                    Spacer()
                    FooterIconButton(symbol: "xmark", help: "閉じる") {
                        closeEditor()
                    }
                    .keyboardShortcut(.cancelAction)
                }
                .padding(.leading, 16)
                .padding(.trailing, 10)
                .padding(.vertical, 8)
                Divider()
                InlineSectionEditor(sectionID: sectionID, onDone: closeEditor)
                    .frame(height: 480)
            }
            .frame(width: 480)
            .background(Color(nsColor: .windowBackgroundColor), in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(.separator, lineWidth: 1))
            .shadow(color: .black.opacity(0.25), radius: 24, y: 8)
        }
        .transition(.opacity.combined(with: .scale(scale: 0.97)))
    }

    /// 右ペイン全体に表示する設定(一般設定のみ。セクション管理はサイドバーに一本化)
    private var settingsPane: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                FooterIconButton(symbol: "chevron.left", help: "監視画面に戻る") {
                    screen = .main
                }
                .keyboardShortcut(.cancelAction)
                Image(systemName: "gearshape")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                Text("設定")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.secondary)
                Spacer()
            }
            .padding(.leading, 8)
            .padding(.trailing, 14)
            .padding(.top, 8)
            .padding(.bottom, 6)
            GeneralSettingsView()
        }
        .frame(maxWidth: .infinity)
    }

    // MARK: - Sidebar

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("セクション")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(.secondary)
                Spacer()
                Button {
                    addSection()
                } label: {
                    Image(systemName: "plus")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                        .frame(width: 20, height: 20)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("セクションを追加")
                .disabled(state.configs.count >= SectionConfig.maxSections)
            }
            .padding(.leading, 14)
            .padding(.trailing, 8)
            .padding(.top, 10)
            .padding(.bottom, 2)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 1) {
                    ForEach(state.configs) { config in
                        SidebarRow(
                            config: config,
                            count: sectionItems(config.id).count,
                            onEdit: { openEditor(config.id) },
                            onToggleVisibility: { toggleVisibility(config.id) }
                        )
                        .dropDestination(for: String.self) { draggedIDs, _ in
                            guard let draggedID = draggedIDs.first else { return false }
                            moveSection(draggedID: draggedID, targetID: config.id)
                            return true
                        } isTargeted: { targeted in
                            if targeted {
                                dropTargetID = config.id.uuidString
                            } else if dropTargetID == config.id.uuidString {
                                dropTargetID = nil
                            }
                        }
                        .overlay(alignment: .top) {
                            if dropTargetID == config.id.uuidString {
                                RoundedRectangle(cornerRadius: 1)
                                    .fill(Color.accentColor)
                                    .frame(height: 2)
                            }
                        }
                    }
                }
                .padding(6)
            }
            Divider()
            SidebarNavRow(
                title: "設定",
                symbol: "gearshape",
                isSelected: screen == .settings
            ) {
                screen = screen == .settings ? .main : .settings
            }
            .padding(6)
        }
        .frame(width: 200)
    }

    private func sectionItems(_ id: UUID) -> [WorkItem] {
        state.snapshot?.sections.first { $0.id == id }?.items ?? []
    }

    private func toggleVisibility(_ id: UUID) {
        var sections = SectionConfigStore().load()
        guard let index = sections.firstIndex(where: { $0.id == id }) else { return }
        sections[index].isVisible.toggle()
        SectionConfigStore().save(sections)
        state.configs = sections
    }

    private func addSection() {
        var sections = SectionConfigStore().load()
        guard sections.count < SectionConfig.maxSections else { return }
        let new = SectionConfig(
            id: UUID(),
            name: "新しいセクション",
            query: SectionQueryForm().buildQuery(),
            notifyOnNewMatch: true,
            notifyOnCIChange: false,
            notifyOnReviewDecision: false,
            includeInBadge: false
        )
        sections.append(new)
        SectionConfigStore().save(sections)
        state.configs = sections
        openEditor(new.id)
    }

    // MARK: - Columns

    /// 左列: 単一のスクロール領域にセクションを設定順にグループ表示。
    /// 見出しクリックで折りたたみでき、状態はUserDefaultsに記憶される。
    private var workColumn: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                let visibleConfigs = state.configs.filter(\.isVisible)
                if visibleConfigs.isEmpty {
                    Text("表示中のセクションがありません(サイドバーから追加・表示できます)")
                        .font(.system(size: 12))
                        .foregroundStyle(.tertiary)
                        .padding(12)
                } else {
                    ForEach(visibleConfigs) { config in
                        sectionGroup(config)
                    }
                }
            }
            .padding(.horizontal, 6)
            .padding(.bottom, 12)
        }
        .frame(maxWidth: .infinity)
    }

    private func sectionGroup(_ config: SectionConfig) -> some View {
        let sectionSnapshot = state.snapshot?.sections.first { $0.id == config.id }
        let items = sectionSnapshot?.items ?? []
        let isCollapsed = collapsedSectionIDs.contains(config.id.uuidString)

        return VStack(alignment: .leading, spacing: 0) {
            Button {
                toggleCollapsed(config.id)
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(.tertiary)
                        .rotationEffect(isCollapsed ? .zero : .degrees(90))
                    Image(systemName: config.symbolName)
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                    Text(config.name)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.secondary)
                    Text("\(items.count)")
                        .font(.system(size: 12, weight: .medium))
                        .monospacedDigit()
                        .foregroundStyle(.tertiary)
                    if items.contains(where: { $0.pullRequest?.isCIFailing == true }) {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .font(.system(size: 12))
                            .foregroundStyle(.red)
                    }
                    Spacer()
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            // クリック=折りたたみ、ドラッグ=並び替え
            .draggable(config.id.uuidString)
            .padding(.horizontal, 8)
            .padding(.top, 14)
            .padding(.bottom, 6)

            if let errorMessage = sectionSnapshot?.errorMessage {
                Text("クエリエラー: \(errorMessage)")
                    .font(.system(size: 12))
                    .foregroundStyle(.red)
                    .lineLimit(2)
                    .padding(.horizontal, 8)
                    .padding(.bottom, 4)
            }

            if !isCollapsed {
                rows(of: items) { item in
                    itemRow(item)
                }
            }
        }
        .dropDestination(for: String.self) { draggedIDs, _ in
            guard let draggedID = draggedIDs.first else { return false }
            moveSection(draggedID: draggedID, targetID: config.id)
            return true
        } isTargeted: { targeted in
            if targeted {
                dropTargetID = config.id.uuidString
            } else if dropTargetID == config.id.uuidString {
                dropTargetID = nil
            }
        }
        .overlay(alignment: .top) {
            if dropTargetID == config.id.uuidString {
                RoundedRectangle(cornerRadius: 1)
                    .fill(Color.accentColor)
                    .frame(height: 2)
                    .padding(.horizontal, 8)
            }
        }
    }

    private func toggleCollapsed(_ id: UUID) {
        withAnimation(.easeOut(duration: 0.15)) {
            if !collapsedSectionIDs.insert(id.uuidString).inserted {
                collapsedSectionIDs.remove(id.uuidString)
            }
        }
        UserDefaults.standard.set(Array(collapsedSectionIDs), forKey: AppController.DefaultsKey.collapsedSections)
    }

    /// ドロップ先のセクションの位置へ移動する(下方向へのドラッグは後ろに、上方向は前に入る)。
    /// 保存先は設定画面と同じstoreなので双方向に同期し、表示は即時反映する。
    private func moveSection(draggedID: String, targetID: UUID) {
        guard draggedID != targetID.uuidString else { return }
        var sections = SectionConfigStore().load()
        guard let from = sections.firstIndex(where: { $0.id.uuidString == draggedID }),
              let target = sections.firstIndex(where: { $0.id == targetID }),
              from != target else { return }
        let moved = sections.remove(at: from)
        sections.insert(moved, at: target)
        SectionConfigStore().save(sections)
        state.configs = sections
    }

    @ViewBuilder
    private func itemRow(_ item: WorkItem) -> some View {
        switch item {
        case let .pullRequest(pr):
            prRow(pr)
        case let .issue(issue):
            ItemRow(url: issue.url) {
                HStack(alignment: .top, spacing: 10) {
                    glyph("smallcircle.filled.circle", style: AnyShapeStyle(.tertiary))
                    VStack(alignment: .leading, spacing: 3) {
                        titleText(issue.title)
                        metaLine([
                            meta("\(issue.repository)#\(issue.number)"),
                            relativeTime(issue.updatedAt),
                        ])
                        if !issue.labels.isEmpty {
                            LabelChips(labels: issue.labels)
                        }
                    }
                }
            }
        }
    }

    private var notificationColumn: some View {
        zone(
            title: "通知",
            symbolName: "bell",
            count: state.snapshot?.notifications.count,
            onMarkAllRead: { controller.markAllNotificationsRead() }
        ) {
            rows(of: state.snapshot?.notifications ?? []) { item in
                notificationRow(item)
            }
        }
        .frame(maxWidth: .infinity)
    }

    /// 右端のアイコンレール: 通知ペインの開閉トグル(ベル+件数)。
    private var notificationRail: some View {
        VStack(spacing: 0) {
            NotificationRailToggle(
                isOn: notificationsPaneVisible,
                count: state.unreadNotificationCount
            ) {
                withAnimation(.easeOut(duration: 0.15)) {
                    notificationsPaneVisible.toggle()
                }
                UserDefaults.standard.set(
                    notificationsPaneVisible,
                    forKey: AppController.DefaultsKey.notificationsPaneVisible
                )
            }
            Spacer()
        }
        .padding(.vertical, 8)
        .padding(.horizontal, 4)
        .frame(width: 40)
    }

    /// 通知行: クリックでコメント全文の展開をトグル、GitHubへはリンクアイコン(↗)から。
    private func notificationRow(_ item: NotificationItem) -> some View {
        let isExpanded = expandedNotificationIDs.contains(item.id)
        return HoverRow {
            if item.commentExcerpt?.isEmpty == false {
                withAnimation(.easeOut(duration: 0.15)) {
                    if !expandedNotificationIDs.insert(item.id).inserted {
                        expandedNotificationIDs.remove(item.id)
                    }
                }
            }
        } content: {
            HStack(alignment: .top, spacing: 10) {
                glyph(
                    Self.reasonSymbol(item.reason),
                    style: AnyShapeStyle(.secondary),
                    size: Self.glyphPointSize(forSymbol: Self.reasonSymbol(item.reason))
                )
                VStack(alignment: .leading, spacing: 3) {
                    titleText(item.title)
                    if let excerpt = item.commentExcerpt, !excerpt.isEmpty {
                        CommentExcerptView(
                            author: item.commentAuthor,
                            commentBody: excerpt,
                            isExpanded: isExpanded
                        )
                    }
                    metaLine([
                        meta(item.repository),
                        meta(Self.localizedReason(item.reason)),
                        relativeTime(item.updatedAt),
                    ])
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                RowIconButton(symbol: "checkmark", help: "既読にする") {
                    controller.markNotificationRead(item.id)
                }
                // コメントがある通知はアンカー付きURL(該当コメント位置)を優先する
                if let url = item.commentWebURL ?? item.webURL {
                    RowIconButton(symbol: "arrow.up.right", help: "GitHubで開く") {
                        NSWorkspace.shared.open(url)
                    }
                }
            }
        }
    }

    // MARK: - Zone(固定ヘッダ + スクロール領域)

    private func zone(
        title: String,
        symbolName: String? = nil,
        count: Int?,
        showWarning: Bool = false,
        errorMessage: String? = nil,
        onMarkAllRead: (() -> Void)? = nil,
        @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    if let symbolName {
                        Image(systemName: symbolName)
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                    }
                    Text(title)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.secondary)
                    if let count {
                        Text("\(count)")
                            .font(.system(size: 12, weight: .medium))
                            .monospacedDigit()
                            .foregroundStyle(.tertiary)
                    }
                    if showWarning {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .font(.system(size: 12))
                            .foregroundStyle(.red)
                    }
                    Spacer()
                    if let onMarkAllRead {
                        RowIconButton(symbol: "checkmark.circle", help: "すべて既読にする", action: onMarkAllRead)
                    }
                }
                if let errorMessage {
                    Text("クエリエラー: \(errorMessage)")
                        .font(.system(size: 12))
                        .foregroundStyle(.red)
                        .lineLimit(2)
                }
            }
            .padding(.horizontal, 14)
            .padding(.top, 14)
            .padding(.bottom, 8)

            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    content()
                }
                .padding(.horizontal, 6)
                .padding(.bottom, 12)
            }
        }
    }

    @ViewBuilder
    private func rows<Item: Identifiable>(
        of items: [Item],
        @ViewBuilder row: @escaping (Item) -> some View
    ) -> some View {
        if items.isEmpty {
            Text("なし")
                .font(.system(size: 13))
                .foregroundStyle(.tertiary)
                .padding(.horizontal, 10)
                .padding(.top, 8)
        } else {
            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                if index > 0 {
                    // 行の区切りは余白ではなくインセット付きDividerで示す(テキストの先頭に揃える)
                    Divider()
                        .padding(.leading, 38)
                }
                row(item)
            }
        }
    }

    // MARK: - Rows

    private func prRow(_ pr: PullRequest) -> some View {
        ItemRow(url: pr.url) {
            HStack(alignment: .top, spacing: 10) {
                ciGlyph(pr.ciState)
                VStack(alignment: .leading, spacing: 3) {
                    titleText(pr.title, dimmed: pr.isDraft)
                    metaLine(prMeta(pr))
                    if !pr.labels.isEmpty {
                        LabelChips(labels: pr.labels)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if !pr.reviewers.isEmpty {
                    ReviewerStack(reviewers: pr.reviewers)
                }
            }
        }
    }

    private func prMeta(_ pr: PullRequest) -> [Text] {
        var parts: [Text] = [meta("\(pr.repository)#\(pr.number)")]
        if pr.isDraft {
            parts.append(meta("Draft"))
        }
        parts.append(relativeTime(pr.updatedAt))
        return parts
    }

    /// 彩色は失敗のみ。成功・保留は灰色に沈めて「色 = 要行動」を保つ
    @ViewBuilder
    private func ciGlyph(_ ciState: PullRequest.CIState) -> some View {
        switch ciState {
        case .failure, .error:
            glyph("xmark.circle.fill", style: AnyShapeStyle(.red))
        case .success:
            glyph("checkmark.circle", style: AnyShapeStyle(.tertiary))
        case .pending, .expected:
            glyph("circle.dotted", style: AnyShapeStyle(.tertiary))
        case .none:
            Color.clear.frame(width: 20, height: 20)
        }
    }

    /// 行頭グリフ。円形シンボル(CI状態)は14ptで枠いっぱいに描かれるが、
    /// 開いた線画(通知の種類アイコン)は同ポイントだと小さく写るため、光学補正sizeを渡せる。
    private func glyph(_ systemName: String, style: AnyShapeStyle, size: CGFloat = 14) -> some View {
        Image(systemName: systemName)
            .font(.system(size: size))
            .foregroundStyle(style)
            .frame(width: 18)
            .padding(.top, 1)
    }

    // MARK: - Text building blocks

    private func titleText(_ title: String, dimmed: Bool = false) -> some View {
        Text(title)
            .font(.system(size: 14, weight: .medium))
            .foregroundStyle(dimmed ? AnyShapeStyle(.secondary) : AnyShapeStyle(.primary))
            .lineLimit(1)
    }

    private func metaLine(_ parts: [Text]) -> some View {
        parts
            .reduce(nil as Text?) { joined, part in
                joined.map { $0 + Text(" · ").foregroundStyle(.quaternary) + part } ?? part
            }
            .map {
                $0.lineLimit(1)
                    .truncationMode(.middle)
            }
    }

    private func meta(_ string: String) -> Text {
        Text(string)
            .font(.system(size: 12))
            .foregroundStyle(.secondary)
    }

    private func relativeTime(_ date: Date) -> Text {
        Text(date, format: .relative(presentation: .named))
            .font(.system(size: 12))
            .foregroundStyle(.tertiary)
    }

    /// 通知の種類を示すアイコン(未読はカラムの性質上自明なので、色ではなく形で種類を伝える)
    static func reasonSymbol(_ reason: String) -> String {
        switch reason {
        case "mention", "team_mention": "at"
        case "review_requested": "eye"
        case "comment": "bubble.left"
        case "author": "person"
        case "assign": "person.badge.plus"
        case "ci_activity": "gearshape"
        case "state_change": "arrow.triangle.branch"
        case "subscribed": "bell"
        default: "bell"
        }
    }

    /// 実描画サイズが14±1ptになるようシンボルごとに指定ptを補正する。
    /// (円形シンボルは指定ptちょうどに描かれるが、その他は12〜19とばらつくため。実測に基づく)
    static func glyphPointSize(forSymbol symbol: String) -> CGFloat {
        switch symbol {
        case "at", "gearshape", "person.badge.plus": 13
        case "eye", "bubble.left": 12.5
        case "person", "arrow.triangle.branch": 15
        default: 13.5  // bell等
        }
    }

    static func localizedReason(_ reason: String) -> String {
        switch reason {
        case "mention": "メンション"
        case "team_mention": "チームメンション"
        case "review_requested": "レビュー依頼"
        case "comment": "コメント"
        case "author": "自分のスレッド"
        case "assign": "アサイン"
        case "ci_activity": "CI"
        case "state_change": "状態変更"
        case "subscribed": "購読"
        default: reason
        }
    }

    // MARK: - Status banner

    /// 通常時は出ないバナー。異常時(認証・レート制限・ネットワーク断)だけ現れる(騒がない)。
    private var statusBanner: (some View)? {
        let content: (text: String, color: Color)? = switch state.status {
        case let .authError(message):
            (message, .red)
        case let .rateLimited(until):
            if let until {
                ("レート制限中(\(until.formatted(date: .omitted, time: .shortened))に再開)", .orange)
            } else {
                ("レート制限中", .orange)
            }
        case .networkError:
            ("オフライン — 前回の取得結果を表示しています", .secondary)
        default:
            nil
        }
        guard let content else { return Optional<AnyView>.none }
        return AnyView(
            Text(content.text)
                .font(.system(size: 12))
                .foregroundStyle(content.color)
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
        )
    }
}

/// 通知の最新コメント抜粋。通常は2行、行クリック(親がトグル)で全文へ行内展開する。
/// 本文はMarkdownのインライン記法(太字・コード・リンク等)をレンダリングし、改行を保持する。
private struct CommentExcerptView: View {
    let author: String?
    let commentBody: String
    let isExpanded: Bool

    var body: some View {
        composedText
            .lineLimit(isExpanded ? nil : 2)
            .padding(isExpanded ? 6 : 0)
            .background(
                isExpanded ? Color.primary.opacity(0.05) : Color.clear,
                in: RoundedRectangle(cornerRadius: 5)
            )
    }

    private var composedText: Text {
        let bodyText = markdownText(commentBody)
            .font(.system(size: 13))
            .foregroundStyle(.secondary)
        guard let author, !author.isEmpty else { return bodyText }
        return Text("\(author)  ")
            .font(.system(size: 13, weight: .medium))
            .foregroundStyle(.secondary)
            + bodyText
    }

    private func markdownText(_ string: String) -> Text {
        guard let attributed = try? AttributedString(
            markdown: string,
            options: AttributedString.MarkdownParsingOptions(
                interpretedSyntax: .inlineOnlyPreservingWhitespace
            )
        ) else {
            return Text(string)
        }
        return Text(attributed)
    }
}

/// PR/issue行の3行目に出すラベルチップ。色はドットで示し、チップ自体は静かに保つ。
private struct LabelChips: View {
    let labels: [LabelTag]

    private static let maxChips = 4

    var body: some View {
        HStack(spacing: 4) {
            ForEach(labels.prefix(Self.maxChips), id: \.name) { label in
                HStack(spacing: 3) {
                    Circle()
                        .fill(Color(labelHex: label.colorHex))
                        .frame(width: 7, height: 7)
                    Text(label.name)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(Color.primary.opacity(0.05), in: Capsule())
            }
            if labels.count > Self.maxChips {
                Text("+\(labels.count - Self.maxChips)")
                    .font(.system(size: 12, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(.tertiary)
            }
        }
    }
}

private extension Color {
    /// GitHubのラベル色("d73a4a" 形式の6桁hex)から生成する
    init(labelHex: String) {
        var value: UInt64 = 0
        guard labelHex.count == 6, Scanner(string: labelHex).scanHexInt64(&value) else {
            self = .gray
            return
        }
        self.init(
            red: Double((value >> 16) & 0xFF) / 255,
            green: Double((value >> 8) & 0xFF) / 255,
            blue: Double(value & 0xFF) / 255
        )
    }
}

/// PR行のレビュワー表示: レビュー済みは通常表示+状態ドット(承認=緑/要修正=橙)、
/// 依頼中(再依頼含む)は半透明。重ねて並べ、多い場合は+Nで省略する。
private struct ReviewerStack: View {
    let reviewers: [PullRequest.Reviewer]

    private static let maxAvatars = 4

    var body: some View {
        HStack(spacing: -5) {
            ForEach(reviewers.prefix(Self.maxAvatars), id: \.login) { reviewer in
                ReviewerAvatar(reviewer: reviewer)
            }
            if reviewers.count > Self.maxAvatars {
                Text("+\(reviewers.count - Self.maxAvatars)")
                    .font(.system(size: 12, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .padding(.leading, 8)
            }
        }
        .padding(.top, 1)
    }
}

private struct ReviewerAvatar: View {
    let reviewer: PullRequest.Reviewer

    var body: some View {
        AsyncImage(url: reviewer.avatarURL) { image in
            image.resizable()
        } placeholder: {
            Circle().fill(.quaternary)
        }
        .frame(width: 20, height: 20)
        .clipShape(Circle())
        // 重なりの境界: 背景色の縁取りの上に状態リングを重ねる(重ねても弧が見えて状態が分かる)
        .overlay(Circle().stroke(Color(nsColor: .windowBackgroundColor), lineWidth: 3))
        .overlay {
            if let ringColor {
                Circle().stroke(ringColor, lineWidth: 1.5)
            }
        }
        .opacity(reviewer.state == .requested ? 0.4 : 1)
        .help(helpText)
    }

    /// レビュー結果を示すリング色(承認=緑 / 要修正=橙 / コメント=灰、依頼中=なし)
    private var ringColor: Color? {
        switch reviewer.state {
        case .approved: .green
        case .changesRequested: .orange
        case .commented: .gray
        case .requested: nil
        }
    }

    private var helpText: String {
        let stateLabel = switch reviewer.state {
        case .requested: "レビュー待ち"
        case .approved: "承認済み"
        case .changesRequested: "要修正"
        case .commented: "コメント済み"
        }
        return "\(reviewer.login)(\(stateLabel))"
    }
}

/// クリックアクションを持つhover行(Buttonでないコンテナ)。内側のButtonが優先される。
private struct HoverRow<Content: View>: View {
    let onTap: () -> Void
    @ViewBuilder let content: () -> Content

    @State private var isHovering = false

    var body: some View {
        content()
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 10)
            .padding(.vertical, 10)
            .contentShape(RoundedRectangle(cornerRadius: 6))
            .background(
                isHovering ? Color.primary.opacity(0.06) : Color.clear,
                in: RoundedRectangle(cornerRadius: 6)
            )
            .onHover { isHovering = $0 }
            .onTapGesture(perform: onTap)
    }
}

/// 行内の小さな操作アイコン(既読✓・GitHubで開く↗など)。
private struct RowIconButton: View {
    let symbol: String
    let help: String
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(isHovering ? AnyShapeStyle(.secondary) : AnyShapeStyle(.tertiary))
                .frame(width: 22, height: 22)
                .contentShape(RoundedRectangle(cornerRadius: 5))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.primary.opacity(0.08) : Color.clear,
            in: RoundedRectangle(cornerRadius: 5)
        )
        .onHover { isHovering = $0 }
        .help(help)
    }
}

/// 通知レールのトグルボタン(ベル+未読件数)。開いているときは背景が付く。
private struct NotificationRailToggle: View {
    let isOn: Bool
    let count: Int
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: "bell")
                .font(.system(size: 17))
                .foregroundStyle(.secondary)
                // 未読件数はアイコン右上に重なるバッジで示す(0件は非表示)
                .overlay(alignment: .topTrailing) {
                    if count > 0 {
                        Text(count > 99 ? "99+" : "\(count)")
                            .font(.system(size: 9, weight: .bold))
                            .monospacedDigit()
                            .foregroundStyle(.white)
                            .padding(.horizontal, 4)
                            .padding(.vertical, 1.5)
                            .background(Capsule().fill(.red))
                            .offset(x: 9, y: -7)
                    }
                }
                .frame(width: 30, height: 30)
                .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain)
        .background(
            isOn
                ? Color.primary.opacity(0.09)
                : (isHovering ? Color.primary.opacity(0.06) : Color.clear),
            in: RoundedRectangle(cornerRadius: 6)
        )
        .onHover { isHovering = $0 }
        .help(isOn ? "通知を隠す" : "通知を表示")
    }
}

/// フッタの控えめなアイコンボタン。通常はtertiary、ホバーで浮き上がる。
private struct FooterIconButton: View {
    let symbol: String
    let help: String
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 12))
                .foregroundStyle(isHovering ? AnyShapeStyle(.secondary) : AnyShapeStyle(.tertiary))
                .frame(width: 24, height: 24)
                .contentShape(RoundedRectangle(cornerRadius: 5))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 5)
        )
        .onHover { isHovering = $0 }
        .help(help)
    }
}

/// サイドバー下部のナビ行(設定)。選択中は背景が付く。
private struct SidebarNavRow: View {
    let title: String
    let symbol: String
    let isSelected: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: symbol)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .frame(width: 18)
                Text(title)
                    .font(.system(size: 14))
                    .foregroundStyle(.primary)
                Spacer()
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
            .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain)
        .background(
            isSelected
                ? Color.primary.opacity(0.09)
                : (isHovering ? Color.primary.opacity(0.06) : Color.clear),
            in: RoundedRectangle(cornerRadius: 6)
        )
        .onHover { isHovering = $0 }
    }
}

/// サイドバーのセクション行。ホバーで編集(⚙)と表示切り替え(👁)を出す。
private struct SidebarRow: View {
    let config: SectionConfig
    let count: Int
    let onEdit: () -> Void
    let onToggleVisibility: () -> Void

    @State private var isHovering = false

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: config.symbolName)
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .frame(width: 18)
            Text(config.name)
                .font(.system(size: 14))
                .foregroundStyle(config.isVisible ? AnyShapeStyle(.primary) : AnyShapeStyle(.tertiary))
                .lineLimit(1)
            Spacer(minLength: 4)
            if isHovering {
                Button(action: onEdit) {
                    Image(systemName: "gearshape")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .help("セクション設定")
                Button(action: onToggleVisibility) {
                    Image(systemName: config.isVisible ? "eye" : "eye.slash")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .help(config.isVisible ? "一覧から隠す" : "一覧に表示する")
            } else if !config.isVisible {
                Image(systemName: "eye.slash")
                    .font(.system(size: 12))
                    .foregroundStyle(.tertiary)
            } else {
                Text("\(count)")
                    .font(.system(size: 12, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(.tertiary)
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .contentShape(Rectangle())
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 6)
        )
        .onHover { isHovering = $0 }
        .draggable(config.id.uuidString)
    }
}

/// storeを直接編集するインライン版エディタ(サイドバーの⚙から1クリックで開く)。
struct InlineSectionEditor: View {
    let sectionID: UUID
    var onDone: () -> Void

    @State private var sections: [SectionConfig] = []

    var body: some View {
        Group {
            if let index = sections.firstIndex(where: { $0.id == sectionID }) {
                SectionEditorView(
                    section: $sections[index],
                    onDone: onDone,
                    onDelete: {
                        sections.removeAll { $0.id == sectionID }
                        onDone()
                    }
                )
            } else {
                Text("セクションが見つかりません")
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .onAppear { sections = SectionConfigStore().load() }
        .onChange(of: sections) { _, newValue in SectionConfigStore().save(newValue) }
    }
}

/// hover状態を持つ行。クリックでブラウザを開く。
private struct ItemRow<Content: View>: View {
    let url: URL?
    @ViewBuilder let content: () -> Content

    @State private var isHovering = false

    var body: some View {
        Button {
            if let url {
                NSWorkspace.shared.open(url)
            }
        } label: {
            content()
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 10)
                .padding(.vertical, 10)
                .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 6)
        )
        .onHover { isHovering = $0 }
    }
}

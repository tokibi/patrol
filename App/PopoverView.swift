import Core
import SwiftUI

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
    @State private var collapsedNotificationHostKeys: Set<String> = Set(
        UserDefaults.standard.stringArray(forKey: AppController.DefaultsKey.collapsedNotificationHosts) ?? []
    )
    /// 通知欄グループの希望高さ(比率のもと)。ドラッグ確定時に保存する
    @State private var notificationGroupPreferredHeights: [String: Double] =
        UserDefaults.standard.dictionary(forKey: AppController.DefaultsKey.notificationGroupHeights)?
            .compactMapValues { $0 as? Double } ?? [:]
    /// グループ境界ドラッグ開始時点の上下グループ高さのペア(転送の基準値)。確定でnilに戻す
    @State private var dragBaseGroupHeights: (CGFloat, CGFloat)?
    @State private var dropTargetID: String?
    /// サイドバー行のビューポート座標フレーム(ドロップ先判定用)
    @State private var sidebarRowFrames: [String: CGRect] = [:]
    /// ドラッグ並び替え中のセクションid(uuidString)。ドラッグ中の行を薄く表示する
    @State private var draggingSectionID: String?
    @State private var jumpTargetID: String?
    @State private var confirmingMarkAll = false
    @State private var confirmingClearTimeline = false
    @State private var expandedNotificationIDs: Set<String> = []
    @State private var notificationsPaneVisible: Bool =
        UserDefaults.standard.object(forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true
    @State private var timelinePaneVisible: Bool =
        UserDefaults.standard.bool(forKey: AppController.DefaultsKey.timelinePaneVisible)
    @State private var sidebarWidth: CGFloat = Self.storedWidth(
        forKey: AppController.DefaultsKey.sidebarWidth, default: 200
    )
    @State private var workColumnWidth: CGFloat = Self.initialWorkColumnWidth()
    @State private var notificationColumnWidth: CGFloat = Self.storedWidth(
        forKey: AppController.DefaultsKey.notificationColumnWidth, default: 390
    )
    @State private var timelineColumnWidth: CGFloat = Self.storedWidth(
        forKey: AppController.DefaultsKey.timelineColumnWidth, default: 320
    )
    /// 境界ドラッグ開始時点の隣接ペイン幅のペア(転送の基準値)。ドラッグ確定でnilに戻す
    @State private var dragBaseWidths: (CGFloat, CGFloat)?

    var body: some View {
        ZStack {
            VStack(alignment: .leading, spacing: 0) {
                if screen == .main, let banner = statusBanner {
                    banner
                    Divider()
                }
                HStack(alignment: .top, spacing: 0) {
                    sidebar
                    ResizableDivider(
                        onDrag: { resizeSidebarBoundary(by: $0) },
                        onCommit: endPaneDrag
                    )
                    if screen == .settings {
                        settingsPane
                    } else {
                        workColumn
                        if timelinePaneVisible {
                            ResizableDivider(
                                onDrag: { resizeTimelineBoundary(by: $0) },
                                onCommit: endPaneDrag
                            )
                            timelineColumn
                        }
                        if notificationsPaneVisible {
                            ResizableDivider(
                                onDrag: { resizeNotificationBoundary(by: $0) },
                                onCommit: endPaneDrag
                            )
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
        .frame(width: derivedPopoverWidth)
        // ウィンドウ左右端の不可視ハンドルで一覧の幅を増減する(MenuBarExtraのウィンドウは
        // コンテンツサイズに追従するため、ルートの幅を変えればウィンドウごと変わる)
        .overlay(alignment: .leading) {
            WidthDragHandle(onDrag: { resizeWorkColumn(by: -$0) }, onCommit: endPaneDrag)
                .frame(width: 8)
        }
        .overlay(alignment: .trailing) {
            WidthDragHandle(onDrag: { resizeWorkColumn(by: $0) }, onCommit: endPaneDrag)
                .frame(width: 8)
        }
        // MenuBarExtraのデフォルトは壁紙が透けるマテリアル。不透明にして読みやすさを優先する
        .background(Color(nsColor: .windowBackgroundColor))
        // UI文言は日本語ハードコードなので、相対時刻などのロケール依存文字列も日本語に固定する
        .environment(\.locale, Locale(identifier: "ja_JP"))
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
            GeneralSettingsView(controller: controller)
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
                    let groups = hostGroups(state.configs)
                    ForEach(Array(groups.enumerated()), id: \.offset) { index, group in
                        if let host = group.host {
                            sidebarHostLabel(host, isFirst: index == 0)
                        } else if groups.count > 1 {
                            // 削除済みホストを参照するセクション。見出しなしだと直前のホストに紛れる
                            sidebarHostLabel(nil, isFirst: index == 0)
                        }
                        ForEach(group.configs) { config in
                            SidebarRow(
                                config: config,
                                count: sectionItems(config.id).count,
                                onSelect: { jumpToSection(config) },
                                onEdit: { openEditor(config.id) },
                                onToggleVisibility: { toggleVisibility(config.id) }
                            )
                            .opacity(draggingSectionID == config.id.uuidString ? 0.5 : 1)
                            .background(GeometryReader { geometry in
                                Color.clear.preference(
                                    key: SidebarRowFramePreference.self,
                                    value: [config.id.uuidString: geometry.frame(in: .named("sidebarDrop"))]
                                )
                            })
                            .overlay {
                                if let edge = dropIndicatorEdge(for: config) {
                                    RoundedRectangle(cornerRadius: 1)
                                        .fill(Color.accentColor)
                                        .frame(height: 2)
                                        .frame(
                                            maxHeight: .infinity,
                                            alignment: edge == .bottom ? .bottom : .top
                                        )
                                }
                            }
                        }
                    }
                }
                .padding(6)
            }
            .coordinateSpace(name: "sidebarDrop")
            .onPreferenceChange(SidebarRowFramePreference.self) { sidebarRowFrames = $0 }
            .background {
                SidebarReorderHandle(
                    rowFrames: sidebarRowFrames,
                    onBegin: { draggingSectionID = $0 },
                    onUpdate: { y in dropTargetID = sidebarDropTarget(atY: y) },
                    onEnd: { y in
                        defer {
                            draggingSectionID = nil
                            dropTargetID = nil
                        }
                        guard let dragged = draggingSectionID,
                              let target = sidebarDropTarget(atY: y),
                              let targetUUID = UUID(uuidString: target) else { return }
                        moveSection(draggedID: dragged, targetID: targetUUID)
                    }
                )
            }
            Divider()
            VStack(spacing: 1) {
                SidebarPaneToggleRow(
                    title: "タイムライン",
                    symbol: "clock.arrow.circlepath",
                    isOn: timelinePaneVisible
                ) {
                    withAnimation(.easeOut(duration: 0.15)) {
                        timelinePaneVisible.toggle()
                    }
                    UserDefaults.standard.set(
                        timelinePaneVisible,
                        forKey: AppController.DefaultsKey.timelinePaneVisible
                    )
                }
                SidebarPaneToggleRow(
                    title: "通知",
                    symbol: "bell",
                    isOn: notificationsPaneVisible,
                    badgeCount: state.unreadNotificationCount
                ) {
                    withAnimation(.easeOut(duration: 0.15)) {
                        notificationsPaneVisible.toggle()
                    }
                    UserDefaults.standard.set(
                        notificationsPaneVisible,
                        forKey: AppController.DefaultsKey.notificationsPaneVisible
                    )
                }
            }
            .padding(6)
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
        .frame(width: sidebarWidth)
    }

    /// ホストのグループ見出し(2ホスト以上のときのみ)。障害中はグレーの注記を添える
    /// (色は灯さない — アプリ内で行動できない継続状態のため)。
    /// nilは削除済みホストを参照するセクションのグループ(「不明なホスト」)
    private func sidebarHostLabel(_ host: GitHubHost?, isFirst: Bool) -> some View {
        let issue = host.flatMap { host in state.snapshot?.hostIssues.first { $0.hostID == host.id } }
        return HStack(spacing: 4) {
            Text(host?.hostname ?? "不明なホスト")
                .foregroundStyle(.tertiary)
            if let issue {
                Text("·")
                    .foregroundStyle(.quaternary)
                Text(issue.message)
                    .foregroundStyle(.tertiary)
            }
        }
        .font(.system(size: 11, weight: .medium))
        .lineLimit(1)
        .padding(.leading, 8)
        .padding(.top, isFirst ? 4 : 12)
        .padding(.bottom, 3)
    }

    // MARK: - Pane resizing(各ペインが自分の幅を持ち、全体幅は導出する)

    private static let minWorkColumnWidth: CGFloat = 300
    private static let railWidth: CGFloat = 40
    private static let sidebarRange: ClosedRange<CGFloat> = 160...400
    private static let notificationRange: ClosedRange<CGFloat> = 260...700
    private static let timelineRange: ClosedRange<CGFloat> = 260...700
    /// 導出される全体幅の上限(一覧の幅の上限として働く)
    private static let maxPopoverWidth: CGFloat = 1680

    /// 全体幅 = 各ペイン幅 + Divider(各1px)+ レールの合計。タイムライン列・通知列のトグルは
    /// ウィンドウ幅の増減として現れ、他ペインの幅には影響しない。
    /// 「全ペインが収まる」が構造的に成立するため、再クランプ処理は不要
    private var derivedPopoverWidth: CGFloat {
        sidebarWidth + 1 + workColumnWidth
            + (timelinePaneVisible ? 1 + timelineColumnWidth : 0)
            + (notificationsPaneVisible ? 1 + notificationColumnWidth : 0)
            + 1 + Self.railWidth
    }

    private static func storedWidth(forKey key: String, default defaultValue: CGFloat) -> CGFloat {
        let value = UserDefaults.standard.double(forKey: key)
        return value > 0 ? value : defaultValue
    }

    /// 旧モデル(全体幅 `popoverWidth` を保存し一覧が残り幅を取る)からの移行:
    /// 一覧幅が未保存なら、旧全体幅から他ペインを差し引いて逆算する
    private static func initialWorkColumnWidth() -> CGFloat {
        let defaults = UserDefaults.standard
        let stored = defaults.double(forKey: AppController.DefaultsKey.workColumnWidth)
        if stored > 0 { return CGFloat(stored) }
        let legacyTotal = defaults.double(forKey: AppController.DefaultsKey.popoverWidth)
        guard legacyTotal > 0 else { return 390 }
        let sidebar = storedWidth(forKey: AppController.DefaultsKey.sidebarWidth, default: 200)
        let notificationVisible = defaults.object(
            forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true
        let notification = notificationVisible
            ? storedWidth(forKey: AppController.DefaultsKey.notificationColumnWidth, default: 390) + 1
            : 0
        let work = CGFloat(legacyTotal) - sidebar - 1 - notification - 1 - railWidth
        return Swift.max(minWorkColumnWidth, work)
    }

    /// ドラッグ確定時にまとめて保存する(ドラッグ中の毎フレーム書き込みを避ける)
    private func commitPaneWidths() {
        let defaults = UserDefaults.standard
        defaults.set(Double(sidebarWidth), forKey: AppController.DefaultsKey.sidebarWidth)
        defaults.set(Double(workColumnWidth), forKey: AppController.DefaultsKey.workColumnWidth)
        defaults.set(Double(notificationColumnWidth), forKey: AppController.DefaultsKey.notificationColumnWidth)
        defaults.set(Double(timelineColumnWidth), forKey: AppController.DefaultsKey.timelineColumnWidth)
    }

    private func endPaneDrag() {
        dragBaseWidths = nil
        commitPaneWidths()
    }

    /// サイドバー|一覧境界: 隣接2ペイン間で幅を転送する(ウィンドウ幅は不変)。
    /// dxは両ペインの許容範囲の積集合に絞る
    private func resizeSidebarBoundary(by dx: CGFloat) {
        let base = dragBaseWidths ?? (sidebarWidth, workColumnWidth)
        dragBaseWidths = base
        let delta = clamp(
            dx,
            min: Self.sidebarRange.lowerBound - base.0,
            max: Swift.min(Self.sidebarRange.upperBound - base.0, base.1 - Self.minWorkColumnWidth)
        )
        sidebarWidth = base.0 + delta
        workColumnWidth = base.1 - delta
    }

    /// 一覧|タイムライン境界: 右ドラッグで一覧が広がりタイムライン列が縮む(ウィンドウ幅は不変)
    private func resizeTimelineBoundary(by dx: CGFloat) {
        let base = dragBaseWidths ?? (workColumnWidth, timelineColumnWidth)
        dragBaseWidths = base
        let delta = clamp(
            dx,
            min: Swift.max(Self.minWorkColumnWidth - base.0, base.1 - Self.timelineRange.upperBound),
            max: base.1 - Self.timelineRange.lowerBound
        )
        workColumnWidth = base.0 + delta
        timelineColumnWidth = base.1 - delta
    }

    /// 通知列の左境界: 左隣(タイムライン表示中はタイムライン列、非表示なら一覧)との間で
    /// 幅を転送する(ウィンドウ幅は不変)
    private func resizeNotificationBoundary(by dx: CGFloat) {
        if timelinePaneVisible {
            let base = dragBaseWidths ?? (timelineColumnWidth, notificationColumnWidth)
            dragBaseWidths = base
            let delta = clamp(
                dx,
                min: Swift.max(Self.timelineRange.lowerBound - base.0, base.1 - Self.notificationRange.upperBound),
                max: Swift.min(Self.timelineRange.upperBound - base.0, base.1 - Self.notificationRange.lowerBound)
            )
            timelineColumnWidth = base.0 + delta
            notificationColumnWidth = base.1 - delta
        } else {
            let base = dragBaseWidths ?? (workColumnWidth, notificationColumnWidth)
            dragBaseWidths = base
            let delta = clamp(
                dx,
                min: Swift.max(Self.minWorkColumnWidth - base.0, base.1 - Self.notificationRange.upperBound),
                max: base.1 - Self.notificationRange.lowerBound
            )
            workColumnWidth = base.0 + delta
            notificationColumnWidth = base.1 - delta
        }
    }

    /// ウィンドウ左右端: 一覧の幅だけを増減する(ウィンドウ幅が変わる)
    private func resizeWorkColumn(by dx: CGFloat) {
        let base = dragBaseWidths ?? (workColumnWidth, 0)
        dragBaseWidths = base
        let otherPanesWidth = derivedPopoverWidth - workColumnWidth
        workColumnWidth = clamp(
            base.0 + dx,
            min: Self.minWorkColumnWidth,
            max: Self.maxPopoverWidth - otherPanesWidth
        )
    }

    private func clamp(_ value: CGFloat, min lower: CGFloat, max upper: CGFloat) -> CGFloat {
        Swift.min(Swift.max(value, lower), Swift.max(lower, upper))
    }

    private func sectionItems(_ id: UUID) -> [WorkItem] {
        state.snapshot?.sections.first { $0.id == id }?.items ?? []
    }

    // MARK: - Host grouping(ホスト2つ以上のときサイドバー・一覧をホスト別に表示する)

    /// ホストごとの表示グループ。セクションの相対順は保存順を保つ。
    /// ホスト1つならラベルなしの1グループ(従来と同じ見た目)。
    /// セクションを持たないホストは出さない(サイドバーはあくまでセクションの一覧)。
    /// 一覧にないホストを参照するセクションは「不明なホスト」として末尾にまとめる
    private func hostGroups(_ configs: [SectionConfig]) -> [(host: GitHubHost?, configs: [SectionConfig])] {
        let hosts = state.hosts
        guard hosts.count > 1 else { return [(nil, configs)] }
        var groups: [(host: GitHubHost?, configs: [SectionConfig])] = hosts
            .map { host in
                (host, configs.filter { ($0.hostID ?? GitHubHost.dotCom.id) == host.id })
            }
            .filter { !$0.configs.isEmpty }
        let knownIDs = Set(hosts.map(\.id))
        let orphans = configs.filter { config in
            guard let hostID = config.hostID else { return false }
            return !knownIDs.contains(hostID)
        }
        if !orphans.isEmpty {
            groups.append((nil, orphans))
        }
        // セクションが1ホストに集中しているなら見出しは情報を持たない(従来と同じ見た目に)
        if groups.count <= 1 {
            return [(nil, groups.first?.configs ?? [])]
        }
        return groups
    }

    /// ホスト別グループを平坦化した表示順(一覧ペインもサイドバーと同じ順で並べる)
    private var orderedConfigs: [SectionConfig] {
        hostGroups(state.configs).flatMap(\.configs)
    }

    /// サイドバー行クリック: 対象セクションを展開して一覧の該当位置へスクロールする。
    /// 非表示セクションは表示に切り替えてからジャンプする(クリックが空振りしないように)。
    private func jumpToSection(_ config: SectionConfig) {
        if screen != .main { screen = .main }
        if !config.isVisible { toggleVisibility(config.id) }
        expandSection(config.id)
        jumpTargetID = config.id.uuidString
    }

    /// 列ヘッダの警告クリック: セクションを展開してCI失敗中の先頭PRへスクロールする。
    private func jumpToFirstFailure(_ config: SectionConfig, items: [WorkItem]) {
        guard let failing = items.first(where: { $0.pullRequest?.isCIFailing == true }) else { return }
        expandSection(config.id)
        jumpTargetID = failing.id
    }

    private func expandSection(_ id: UUID) {
        guard collapsedSectionIDs.remove(id.uuidString) != nil else { return }
        UserDefaults.standard.set(Array(collapsedSectionIDs), forKey: AppController.DefaultsKey.collapsedSections)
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
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    let visibleConfigs = orderedConfigs.filter(\.isVisible)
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
            // initial: 設定画面からのジャンプでは列がこの後に現れるため、出現時にも判定する
            .onChange(of: jumpTargetID, initial: true) { _, target in
                guard let target else { return }
                // 折りたたみ展開・表示切り替えと同フレームだとレイアウト前なので1tick遅らせる
                Task { @MainActor in
                    // ヘッダの .id(String) はLazyVStackがそのセクションを描画するまで
                    // ScrollViewReaderに登録されず、画面から遠いセクションへのscrollToは
                    // 無反応になる。まずForEachのidentity(UUID)で飛ぶ(未描画でも解決
                    // できるが、推定レイアウトのため着地はずれる)
                    withAnimation(.easeOut(duration: 0.2)) {
                        if let sectionID = UUID(uuidString: target) {
                            proxy.scrollTo(sectionID, anchor: .top)
                        } else {
                            proxy.scrollTo(target, anchor: .top)
                        }
                    }
                    // 着地後は目標が描画済みになるので、ヘッダ・行の .id で正確な位置へ
                    // 寄せ直す。周辺の実レイアウト確定で位置が数回ずれるため、収束するまで
                    // 繰り返す(収束済みならscrollToは何もしない)
                    for _ in 0..<6 {
                        try? await Task.sleep(for: .milliseconds(150))
                        guard jumpTargetID == target else { return }
                        withAnimation(.easeOut(duration: 0.15)) {
                            proxy.scrollTo(target, anchor: .top)
                        }
                    }
                    jumpTargetID = nil
                }
            }
        }
        .frame(width: workColumnWidth)
    }

    private func sectionGroup(_ config: SectionConfig) -> some View {
        let sectionSnapshot = state.snapshot?.sections.first { $0.id == config.id }
        let items = sectionSnapshot?.items ?? []
        let isCollapsed = collapsedSectionIDs.contains(config.id.uuidString)

        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                // 行グリフと同じ幅18の列に載せて、開閉シェブロンとCIアイコンの中心を縦に揃える
                Image(systemName: "chevron.right")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.tertiary)
                    .rotationEffect(isCollapsed ? .zero : .degrees(90))
                    .frame(width: 18)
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
                    // 警告は表示だけでなく行動への入口にする(色=要行動、を最後まで案内する)
                    Button {
                        jumpToFirstFailure(config, items: items)
                    } label: {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .font(.system(size: 12))
                            .foregroundStyle(.red)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .help("CI失敗中のPRへ移動")
                }
                Spacer()
            }
            .contentShape(Rectangle())
            // クリック=折りたたみ(内側の警告ボタンが優先される)。
            // 並び替えはサイドバーのドラッグで行う(MenuBarExtraのウィンドウは
            // システムのドラッグ&ドロップが機能しないため、見出しのドラッグは廃止)
            .onTapGesture { toggleCollapsed(config.id) }
            // 行(padding 10)とインセットを揃える
            .padding(.horizontal, 10)
            .padding(.top, 14)
            .padding(.bottom, 6)
            .id(config.id.uuidString)

            if let errorMessage = sectionSnapshot?.errorMessage {
                // ホスト障害は行動できない継続状態なので灯さない(色=要行動の原則。全体はバナーが案内する)。
                // クエリ不正はユーザーが直すものなので赤で示す(赤三角はCIジャンプ専用なのでアイコンは使わない)
                let isHostIssue = state.snapshot?.hostIssues
                    .contains { $0.hostID == config.hostID ?? GitHubHost.dotCom.id } ?? false
                Text(errorMessage)
                    .font(.system(size: 12))
                    .foregroundStyle(isHostIssue ? AnyShapeStyle(.tertiary) : AnyShapeStyle(.red))
                    .lineLimit(2)
                    .padding(.leading, 38)
                    .padding(.trailing, 10)
                    .padding(.bottom, 4)
            }

            if !isCollapsed {
                // 0件は見出しの件数表示で十分なので空文言は出さない(空セクションが場所を取らない)
                rows(of: items) { item in
                    itemRow(item)
                        .id(item.id)
                }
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

    /// ドラッグ中のY座標(sidebarDrop空間)からドロップ先の行を返す。
    /// 行間の余白や上下のはみ出しは最寄りの行に丸める(端までドラッグしても反応が途切れない)
    private func sidebarDropTarget(atY y: CGFloat) -> String? {
        let ordered = sidebarRowFrames.sorted { $0.value.minY < $1.value.minY }
        guard let first = ordered.first, let last = ordered.last else { return nil }
        if y < first.value.minY { return first.key }
        if y >= last.value.maxY { return last.key }
        return ordered.first { y >= $0.value.minY && y < $0.value.maxY }?.key
            ?? ordered.min { abs($0.value.midY - y) < abs($1.value.midY - y) }?.key
    }

    /// 挿入線を出す辺。moveSectionの挿入位置(下方向ドラッグ=対象の後ろ、上方向=前)と
    /// 一致させる。ドラッグ中の行自身の上では出さない(ドロップしても動かないため)
    private func dropIndicatorEdge(for config: SectionConfig) -> Edge? {
        guard dropTargetID == config.id.uuidString,
              let dragging = draggingSectionID,
              dragging != dropTargetID else { return nil }
        let order = orderedConfigs.map(\.id.uuidString)
        guard let from = order.firstIndex(of: dragging),
              let to = order.firstIndex(of: config.id.uuidString) else { return nil }
        return from < to ? .bottom : .top
    }

    /// ドロップ先のセクションの位置へ移動する(下方向へのドラッグは後ろに、上方向は前に入る)。
    /// 保存先は設定画面と同じstoreなので双方向に同期し、表示は即時反映する。
    private func moveSection(draggedID: String, targetID: UUID) {
        guard draggedID != targetID.uuidString else { return }
        var sections = SectionConfigStore().load()
        guard let from = sections.firstIndex(where: { $0.id.uuidString == draggedID }),
              let target = sections.firstIndex(where: { $0.id == targetID }),
              from != target else { return }
        // 表示はホスト別グループなので、ホストをまたぐ移動は意味を持たない(見た目が動かず混乱する)
        guard (sections[from].hostID ?? GitHubHost.dotCom.id) == (sections[target].hostID ?? GitHubHost.dotCom.id)
        else { return }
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
            ItemRow(url: issue.url) { _ in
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
        let items = state.snapshot?.notifications ?? []
        return VStack(spacing: 0) {
            zoneHeader(
                title: "通知",
                symbolName: "bell",
                countText: state.snapshot == nil ? nil : Self.cappedCountText(items.count)
            ) {
                markAllReadAccessory(count: items.count)
            }
            // 2ホスト以上のときだけホスト別グループ(サイドバーと同じルール)。
            // 通知0件のホストも見出しを出す(取得できていることが分かる)
            if state.hosts.count > 1 {
                groupedNotificationList(items)
            } else {
                notificationScrollView(items, emptyText: "なし")
            }
        }
        .frame(width: notificationColumnWidth)
    }

    /// 通知行のスクロール領域(フラット表示とグループ内容の共用)。
    private func notificationScrollView(_ items: [NotificationItem], emptyText: String? = nil) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                rows(of: items, emptyText: emptyText) { item in
                    notificationRow(item)
                }
            }
            .padding(.horizontal, 6)
            .padding(.bottom, 12)
        }
    }

    // MARK: - Notification host groups(多段ペイン: 固定見出し+個別スクロール+高さ調整)

    private static let notificationGroupHeaderHeight: CGFloat = 34
    private static let minNotificationGroupHeight: CGFloat = 60

    /// ホスト順のグループ。一覧にないホストの通知(削除直後の過渡状態)は「不明なホスト」で末尾。
    private func notificationGroups(_ items: [NotificationItem]) -> [(key: String, label: String, items: [NotificationItem])] {
        let byHost = Dictionary(grouping: items, by: \.hostID)
        var groups: [(key: String, label: String, items: [NotificationItem])] = state.hosts.map { host in
            (host.id.uuidString, host.hostname, byHost[host.id] ?? [])
        }
        let knownIDs = Set(state.hosts.map(\.id))
        let orphans = items.filter { !knownIDs.contains($0.hostID) }
        if !orphans.isEmpty {
            groups.append(("unknown-host", "不明なホスト", orphans))
        }
        return groups
    }

    /// 各グループが固定見出し+個別スクロール領域を持つ多段ペイン。見出しは常に見え、
    /// 展開中グループが列の残り高さを保存済みの比率で分け合う。
    /// 最後の展開中グループだけは固定高さにせず残り全高を吸収する: 展開中が1つのときに
    /// 保存値へ縮まず常に最大まで広がり、区切り線の実高さや端数のズレも溜まらない
    private func groupedNotificationList(_ items: [NotificationItem]) -> some View {
        let groups = notificationGroups(items)
        let lastExpandedKey = groups.last { !collapsedNotificationHostKeys.contains($0.key) }?.key
        return GeometryReader { geo in
            let heights = resolvedNotificationGroupHeights(for: groups, totalHeight: geo.size.height)
            VStack(spacing: 0) {
                ForEach(Array(groups.enumerated()), id: \.element.key) { index, group in
                    if index > 0 {
                        notificationGroupBoundary(groups: groups, boundary: index, heights: heights)
                    }
                    notificationGroupHeader(key: group.key, label: group.label, count: group.items.count)
                    if let height = heights[group.key] {
                        // 0件は見出しの件数表示で十分なので空文言は出さない(セクション一覧と同じ流儀)
                        if group.key == lastExpandedKey {
                            notificationScrollView(group.items)
                                .frame(maxHeight: .infinity)
                        } else {
                            notificationScrollView(group.items)
                                .frame(height: height)
                        }
                    }
                }
                Spacer(minLength: 0)
            }
        }
    }

    /// グループ見出し(固定高さ)。クリックで折りたたみ、状態は記憶される。
    private func notificationGroupHeader(key: String, label: String, count: Int) -> some View {
        let isCollapsed = collapsedNotificationHostKeys.contains(key)
        return HStack(spacing: 6) {
            Image(systemName: "chevron.right")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(.tertiary)
                .rotationEffect(isCollapsed ? .zero : .degrees(90))
                .frame(width: 18)
            Text(label)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(.secondary)
            Text(Self.cappedCountText(count))
                .font(.system(size: 12, weight: .medium))
                .monospacedDigit()
                .foregroundStyle(.tertiary)
            Spacer()
        }
        .padding(.horizontal, 10)
        .frame(height: Self.notificationGroupHeaderHeight)
        .contentShape(Rectangle())
        .onTapGesture { toggleNotificationHostCollapsed(key) }
    }

    /// 展開中グループへの高さ配分。保存済みの希望高さの比で残り高さを分ける
    /// (列の高さやグループ数が変わっても比率が保たれる)。折りたたみ中のグループには配らない
    private func resolvedNotificationGroupHeights(
        for groups: [(key: String, label: String, items: [NotificationItem])],
        totalHeight: CGFloat
    ) -> [String: CGFloat] {
        let expandedKeys = groups.map(\.key).filter { !collapsedNotificationHostKeys.contains($0) }
        guard !expandedKeys.isEmpty else { return [:] }
        let fixed = CGFloat(groups.count) * Self.notificationGroupHeaderHeight + CGFloat(groups.count - 1)
        let available = max(0, totalHeight - fixed)
        let preferred = expandedKeys.map {
            max(Self.minNotificationGroupHeight, CGFloat(notificationGroupPreferredHeights[$0] ?? 300))
        }
        let sum = preferred.reduce(0, +)
        var heights: [String: CGFloat] = [:]
        for (key, value) in zip(expandedKeys, preferred) {
            heights[key] = available * value / sum
        }
        return heights
    }

    /// グループ境界。上下に展開中のグループがあるときだけドラッグで高さ配分を調整できる。
    @ViewBuilder
    private func notificationGroupBoundary(
        groups: [(key: String, label: String, items: [NotificationItem])],
        boundary index: Int,
        heights: [String: CGFloat]
    ) -> some View {
        let above = groups[..<index].last { heights[$0.key] != nil }?.key
        let below = groups[index...].first { heights[$0.key] != nil }?.key
        if let above, let below {
            ResizableHorizontalDivider(
                onDrag: { resizeNotificationGroup(above: above, below: below, by: $0, heights: heights) },
                onCommit: endNotificationGroupDrag
            )
        } else {
            Divider()
        }
    }

    /// 境界ドラッグ: 上下の展開中グループ間で高さを転送する。ドラッグ開始時に全展開グループの
    /// 現在高さを希望高さとして固定してから転送する(比率配分による他グループへの波及を防ぐ)
    private func resizeNotificationGroup(above: String, below: String, by dy: CGFloat, heights: [String: CGFloat]) {
        if dragBaseGroupHeights == nil {
            for (key, height) in heights {
                notificationGroupPreferredHeights[key] = Double(height)
            }
        }
        let base = dragBaseGroupHeights ?? (heights[above] ?? 0, heights[below] ?? 0)
        dragBaseGroupHeights = base
        let delta = clamp(
            dy,
            min: Self.minNotificationGroupHeight - base.0,
            max: base.1 - Self.minNotificationGroupHeight
        )
        notificationGroupPreferredHeights[above] = Double(base.0 + delta)
        notificationGroupPreferredHeights[below] = Double(base.1 - delta)
    }

    private func endNotificationGroupDrag() {
        dragBaseGroupHeights = nil
        UserDefaults.standard.set(
            notificationGroupPreferredHeights,
            forKey: AppController.DefaultsKey.notificationGroupHeights
        )
    }

    private func toggleNotificationHostCollapsed(_ key: String) {
        withAnimation(.easeOut(duration: 0.15)) {
            if !collapsedNotificationHostKeys.insert(key).inserted {
                collapsedNotificationHostKeys.remove(key)
            }
        }
        UserDefaults.standard.set(
            Array(collapsedNotificationHostKeys),
            forKey: AppController.DefaultsKey.collapsedNotificationHosts
        )
    }

    /// 通知APIはページングしていない(1ページ=最大50件)ため、50件は「50以上」を意味する
    static func cappedCountText(_ count: Int) -> String {
        count >= 50 ? "50+" : "\(count)"
    }

    /// 全既読は50件を巻き込む取り消せない操作なので、2段階クリックで確定する。
    /// 確認状態は4秒で自動キャンセル。
    @ViewBuilder
    private func markAllReadAccessory(count: Int) -> some View {
        if count > 0 {
            if confirmingMarkAll {
                Button {
                    confirmingMarkAll = false
                    controller.markAllNotificationsRead()
                } label: {
                    Text("\(Self.cappedCountText(count))件を既読にする")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Color.primary.opacity(0.08), in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .help("もう一度クリックで確定")
                .task {
                    try? await Task.sleep(for: .seconds(4))
                    confirmingMarkAll = false
                }
            } else {
                RowIconButton(symbol: "envelope.open", help: "すべて既読にする") {
                    confirmingMarkAll = true
                }
            }
        }
    }

    private var timelineColumn: some View {
        let events = state.timelineEvents
        return zone(
            title: "タイムライン",
            symbolName: "clock.arrow.circlepath",
            countText: nil
        ) {
            clearTimelineAccessory(count: events.count)
        } content: {
            rows(of: events, emptyText: "なし") { event in
                timelineRow(event)
            }
        }
        .frame(width: timelineColumnWidth)
    }

    /// 履歴の全消去は取り消せない操作なので、2段階クリックで確定する(全既読と同じパターン)。
    /// 確認状態は4秒で自動キャンセル。
    @ViewBuilder
    private func clearTimelineAccessory(count: Int) -> some View {
        if count > 0 {
            if confirmingClearTimeline {
                Button {
                    confirmingClearTimeline = false
                    controller.clearTimeline()
                } label: {
                    Text("履歴を消去する")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Color.primary.opacity(0.08), in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .help("もう一度クリックで確定")
                .task {
                    try? await Task.sleep(for: .seconds(4))
                    confirmingClearTimeline = false
                }
            } else {
                RowIconButton(symbol: "trash", help: "履歴をすべて消去") {
                    confirmingClearTimeline = true
                }
            }
        }
    }

    /// タイムライン行: クリックで該当PR/issueをブラウザで開く。
    private func timelineRow(_ event: TimelineEvent) -> some View {
        ItemRow(url: event.url) { _ in
            HStack(alignment: .top, spacing: 10) {
                timelineGlyph(event.kind)
                VStack(alignment: .leading, spacing: 3) {
                    Text(Self.timelineKindLabel(event.kind))
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                    titleText(event.title)
                    metaLine([
                        meta("\(event.repository)#\(event.number)"),
                        meta(event.sectionName),
                        relativeTime(event.occurredAt),
                    ])
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// 彩色は既存方針(色=要行動)に従う: CI失敗=赤、要修正=橙、承認=緑、他は灰
    @ViewBuilder
    private func timelineGlyph(_ kind: TimelineEvent.Kind) -> some View {
        switch kind {
        case .newMatch:
            glyph("plus.circle", style: AnyShapeStyle(.tertiary))
        case .ciFailed:
            glyph("xmark.circle.fill", style: AnyShapeStyle(.red))
        case .ciRecovered:
            glyph("checkmark.circle", style: AnyShapeStyle(.tertiary))
        case .reviewApproved:
            glyph("checkmark.seal", style: AnyShapeStyle(.green))
        case .changesRequested:
            glyph("exclamationmark.bubble", style: AnyShapeStyle(.orange))
        }
    }

    /// macOS通知(Notifier)の文言と揃える(「承認されました」は行ラベルには長いので短縮)
    static func timelineKindLabel(_ kind: TimelineEvent.Kind) -> String {
        switch kind {
        case .newMatch: "追加"
        case .ciFailed: "CI失敗"
        case .ciRecovered: "CI回復"
        case .reviewApproved: "承認"
        case .changesRequested: "修正リクエスト"
        }
    }

    /// 右端のアイコンレール: 通知・タイムラインの各ペインの開閉トグル。
    private var notificationRail: some View {
        VStack(spacing: 4) {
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
            TimelineRailToggle(isOn: timelinePaneVisible) {
                withAnimation(.easeOut(duration: 0.15)) {
                    timelinePaneVisible.toggle()
                }
                UserDefaults.standard.set(
                    timelinePaneVisible,
                    forKey: AppController.DefaultsKey.timelinePaneVisible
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
        } content: { hovering in
            HStack(alignment: .top, spacing: 10) {
                glyph(Self.reasonSymbol(item.reason), style: AnyShapeStyle(.secondary))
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
            }
            // 操作はホバー時だけ右上にオーバーレイで見せる(テキストは常に全幅を使える)。
            // 下敷きは行のhover背景と同じ合成色にして、重なった文字が透けないようにする
            .overlay(alignment: .topTrailing) {
                if hovering {
                    HStack(spacing: 2) {
                        RowIconButton(symbol: "envelope.open", help: "既読にする") {
                            controller.markNotificationRead(item.id)
                        }
                        // コメントがある通知はアンカー付きURL(該当コメント位置)を優先する
                        if let url = item.commentWebURL ?? item.webURL {
                            RowIconButton(symbol: "arrow.up.right", help: "GitHubで開く") {
                                NSWorkspace.shared.open(url)
                            }
                        }
                    }
                    .padding(2)
                    .background {
                        RoundedRectangle(cornerRadius: 7)
                            .fill(Color(nsColor: .windowBackgroundColor))
                            .overlay(RoundedRectangle(cornerRadius: 7).fill(Color.primary.opacity(0.06)))
                    }
                }
            }
        }
    }

    // MARK: - Zone(固定ヘッダ + スクロール領域)

    private func zone(
        title: String,
        symbolName: String? = nil,
        countText: String?,
        @ViewBuilder accessory: () -> some View,
        @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(spacing: 0) {
            zoneHeader(title: title, symbolName: symbolName, countText: countText, accessory: accessory)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    content()
                }
                .padding(.horizontal, 6)
                .padding(.bottom, 12)
            }
        }
    }

    private func zoneHeader(
        title: String,
        symbolName: String? = nil,
        countText: String?,
        @ViewBuilder accessory: () -> some View
    ) -> some View {
        HStack(spacing: 6) {
            if let symbolName {
                Image(systemName: symbolName)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }
            Text(title)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(.secondary)
            if let countText {
                Text(countText)
                    .font(.system(size: 12, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(.tertiary)
            }
            Spacer()
            accessory()
        }
        .padding(.horizontal, 14)
        .padding(.top, 14)
        .padding(.bottom, 8)
    }

    @ViewBuilder
    private func rows<Item: Identifiable>(
        of items: [Item],
        emptyText: String? = nil,
        @ViewBuilder row: @escaping (Item) -> some View
    ) -> some View {
        if items.isEmpty {
            // 空文言は行テキストの開始位置(グリフ列38px)に揃える
            if let emptyText {
                Text(emptyText)
                    .font(.system(size: 13))
                    .foregroundStyle(.tertiary)
                    .padding(.leading, 38)
                    .padding(.top, 8)
            }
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
        ItemRow(url: pr.url) { hovering in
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
                    ReviewerStack(reviewers: pr.reviewers, rowHovered: hovering)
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

    /// 行頭グリフ。全シンボル一律14pt(SF Symbolsの標準的な光学バランスに任せる。
    /// シンボルごとの実寸差はあるが、ptの個別補正はメンテ負債になるためしない)
    private func glyph(_ systemName: String, style: AnyShapeStyle) -> some View {
        Image(systemName: systemName)
            .font(.system(size: 14))
            .foregroundStyle(style)
            .frame(width: 18)
            .padding(.top, 1)
    }

    // MARK: - Text building blocks

    private func titleText(_ title: String, dimmed: Bool = false) -> some View {
        // 日本語タイトルは文末に要点が来ることが多いので2行まで許容する
        Text(title)
            .font(.system(size: 14, weight: .medium))
            .foregroundStyle(dimmed ? AnyShapeStyle(.secondary) : AnyShapeStyle(.primary))
            .lineLimit(2)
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

    /// 通常時は出ないバナー。異常時(認証・レート制限・ネットワーク断・一部ホストの障害)だけ現れる(騒がない)。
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
            // ホスト単位の障害はサイドバーのホスト見出しに常設表示される(バナーには出さない)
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

/// サイドバー行のフレーム収集(ドロップ先判定用)。
private struct SidebarRowFramePreference: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue()) { _, new in new }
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
    let rowHovered: Bool

    private static let maxAvatars = 4

    var body: some View {
        HStack(spacing: -5) {
            ForEach(reviewers.prefix(Self.maxAvatars), id: \.login) { reviewer in
                ReviewerAvatar(reviewer: reviewer, rowHovered: rowHovered)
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
    let rowHovered: Bool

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
            // 行ホバー中は背景がprimary 6%で塗られるので、縁取りにも同じ色を重ねて合成色を一致させる
            if rowHovered {
                Circle().stroke(Color.primary.opacity(0.06), lineWidth: 3)
            }
        }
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
/// contentにはホバー状態を渡す(ホバー時だけ操作アイコンを見せる等に使う)。
private struct HoverRow<Content: View>: View {
    let onTap: () -> Void
    @ViewBuilder let content: (Bool) -> Content

    @State private var isHovering = false

    var body: some View {
        content(isHovering)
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
                // 未読バッジはペインを閉じているときだけ出す(開いていれば内容が見えており重複警告になる)
                .overlay(alignment: .topTrailing) {
                    if !isOn, count > 0 {
                        Text(PopoverView.cappedCountText(count))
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

/// タイムラインレールのトグルボタン(時計)。開いているときは背景が付く。
/// 件数バッジは付けない(履歴の件数は行動を促す情報ではないため)。
private struct TimelineRailToggle: View {
    let isOn: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: "clock.arrow.circlepath")
                .font(.system(size: 15))
                .foregroundStyle(.secondary)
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
        .help(isOn ? "タイムラインを隠す" : "タイムラインを表示")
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

/// サイドバー下部のペイン開閉トグル行(タイムライン・通知)。表示中は持続背景が付く。
/// セクション行との区別: スクロール外の固定ゾーンに置き、件数を常時表示せず、
/// ホバーアクションも持たない(ジャンプではなく開閉という動詞の違いを見た目に対応させる)。
/// badgeCountはペインを閉じているときだけ未読バッジとして出す
/// (開いていれば内容が見えており重複警告になる)。
private struct SidebarPaneToggleRow: View {
    let title: String
    let symbol: String
    let isOn: Bool
    var badgeCount: Int = 0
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
                    .lineLimit(1)
                Spacer()
                if !isOn, badgeCount > 0 {
                    Text(PopoverView.cappedCountText(badgeCount))
                        .font(.system(size: 9, weight: .bold))
                        .monospacedDigit()
                        .foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .padding(.vertical, 1.5)
                        .background(Capsule().fill(.red))
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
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
        .help(isOn ? "\(title)を隠す" : "\(title)を表示")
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

/// サイドバーのセクション行。クリックで一覧の該当セクションへジャンプ、
/// ホバーで編集(⚙)と表示切り替え(👁)を出す。
/// 並び替えドラッグは行自身では扱わない(sidebar側のSidebarReorderHandleが担う)。
private struct SidebarRow: View {
    let config: SectionConfig
    let count: Int
    let onSelect: () -> Void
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
                // 幅200で切れる長い名前はツールチップで全文を示す
                .help(config.name)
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
        // クリック=ジャンプ(内側の⚙/👁ボタンが優先される)
        .onTapGesture(perform: onSelect)
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 6)
        )
        .onHover { isHovering = $0 }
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
/// contentにはホバー状態を渡す(アバター縁取りの背景色補正等に使う)。
private struct ItemRow<Content: View>: View {
    let url: URL?
    @ViewBuilder let content: (Bool) -> Content

    @State private var isHovering = false

    var body: some View {
        Button {
            if let url {
                NSWorkspace.shared.open(url)
            }
        } label: {
            content(isHovering)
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

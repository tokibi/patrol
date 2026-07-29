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
    @State private var editingQueryID: UUID?
    @State private var collapsedQueryIDs: Set<String> = Set(
        UserDefaults.standard.stringArray(forKey: AppController.DefaultsKey.collapsedQueries) ?? []
    )
    /// 折りたたみ中のサイドバーグループ(チャンネルのuuidString)
    @State private var collapsedSidebarGroupIDs: Set<String> = Set(
        UserDefaults.standard.stringArray(forKey: AppController.DefaultsKey.collapsedSidebarChannels) ?? []
    )
    @State private var dropTargetID: String?
    /// 行ターゲットの下半分にいる(= 対象の後ろに挿入する)
    @State private var dropAfterTarget = false
    /// サイドバー行のビューポート座標フレーム(ドロップ先判定用)
    @State private var sidebarRowFrames: [String: CGRect] = [:]
    /// ドラッグ並び替え中のクエリid(uuidString)。ドラッグ中の行を薄く表示する
    @State private var draggingQueryID: String?
    @State private var jumpTargetID: String?
    @State private var confirmingClearTimeline = false
    @State private var rightPaneVisible: Bool = Self.initialRightPaneVisible()
    @State private var sidebarWidth: CGFloat = Self.storedWidth(
        forKey: AppController.DefaultsKey.sidebarWidth, default: 200
    )
    @State private var workColumnWidth: CGFloat = Self.initialWorkColumnWidth()
    @State private var rightPaneWidth: CGFloat = Self.initialRightPaneWidth()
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
                        // フィードとアクティビティは同じチャンネルにスコープされる。
                        // その同属を1本の共有バーで示す(バーの下の2ペイン=このチャンネルの中身)
                        VStack(spacing: 0) {
                            channelContextBar
                            Divider()
                            HStack(alignment: .top, spacing: 0) {
                                workColumn
                                if rightPaneVisible {
                                    ResizableDivider(
                                        onDrag: { resizeRightPaneBoundary(by: $0) },
                                        onCommit: endPaneDrag
                                    )
                                    rightPane
                                }
                            }
                        }
                    }
                }
                // ScrollViewの理想高さは0になるため固定高さが必要
                // (コンテンツが自己サイズを決め、パネルのフレームがそれに追従する)
                .frame(height: 600)
            }
            if let queryID = editingQueryID {
                editorDialog(queryID)
            }
            // フッタ廃止後も⌘Qで終了できるようにする(見えないボタン)
            Button("") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q", modifiers: .command)
                .opacity(0)
                .frame(width: 0, height: 0)
                .accessibilityHidden(true)
        }
        .frame(width: derivedPopoverWidth)
        // ウィンドウ左右端の不可視ハンドルで一覧の幅を増減する(パネルのフレームは
        // onGeometryChange経由でコンテンツサイズに追従するため、ルートの幅を変えれば
        // ウィンドウごと変わる)
        .overlay(alignment: .leading) {
            WidthDragHandle(onDrag: { resizeWorkColumn(by: -$0) }, onCommit: endPaneDrag)
                .frame(width: 8)
        }
        .overlay(alignment: .trailing) {
            WidthDragHandle(onDrag: { resizeWorkColumn(by: $0) }, onCommit: endPaneDrag)
                .frame(width: 8)
        }
        // 枠なしパネルは背景を持たないので、コンテンツ側で不透明な背景を敷いて読みやすくする
        .background(Color(nsColor: .windowBackgroundColor))
        // UI文言は日本語ハードコードなので、相対時刻などのロケール依存文字列も日本語に固定する
        .environment(\.locale, Locale(identifier: "ja_JP"))
    }

    // MARK: - Query editor dialog(同一ウィンドウ内のモーダル。シートはポップオーバーを閉じてしまう)

    private func openEditor(_ id: UUID) {
        withAnimation(.easeOut(duration: 0.15)) {
            editingQueryID = id
        }
    }

    private func closeEditor() {
        withAnimation(.easeOut(duration: 0.15)) {
            editingQueryID = nil
        }
        state.configs = QueryConfigStore().load()
        // 検索式変更・新規クエリのアイテムを次のtickを待たずに取得する
        controller.refreshNow()
    }

    private func editorDialog(_ queryID: UUID) -> some View {
        ZStack {
            Color.black.opacity(0.25)
                .contentShape(Rectangle())
                .onTapGesture { closeEditor() }
            VStack(spacing: 0) {
                HStack {
                    Text("クエリ設定")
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
                InlineQueryEditor(queryID: queryID, onDone: closeEditor)
                    .frame(height: 480)
            }
            .frame(width: 480)
            .background(Color(nsColor: .windowBackgroundColor), in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(.separator, lineWidth: 1))
            .shadow(color: .black.opacity(0.25), radius: 24, y: 8)
        }
        .transition(.opacity.combined(with: .scale(scale: 0.97)))
    }

    /// 右ペイン全体に表示する設定(一般設定のみ。クエリ管理はサイドバーに一本化)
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
            // サイドバーの見出し。並んでいるのはクエリ定義そのもの。
            // 高さ38はチャンネルバーと揃える(同じ14ptテキストの中央揃えでベースラインも一致する)
            HStack(spacing: 6) {
                Image(systemName: "line.3.horizontal.decrease")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .frame(width: 18)
                Text("クエリ")
                    .font(.system(size: 14))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                Spacer()
            }
            .padding(.horizontal, 14)
            .frame(height: 38)
            ScrollView {
                // 通常のVStack。LazyVStackは macOS 26.5 でスクロールバーのknobドラッグ中に
                // LazyLayoutViewCache.updateItemPhasesがpropagate_dirtyの連鎖から収束せず、
                // メインスレッドがGraphHost.flushTransactions()に張り付くlivelockを起こす
                // (docs/freeze-diagnostics.md)。項目数は最大でも数十のためVStackで十分
                // グループはツリーとして示す: クエリ列の左に垂直レール(親アイコンの真下)。
                // 開閉シェブロンはホバー時に行右端へ出す(常設だと左端のアイコンが並びすぎる)。
                // 包含が線で明示されるので、カード(色面)や大きな余白には頼らない
                VStack(alignment: .leading, spacing: 8) {
                    let groups = channelGroups(state.configs)
                    ForEach(Array(groups.enumerated()), id: \.offset) { _, group in
                        let key = Self.groupKey(group.channel)
                        VStack(alignment: .leading, spacing: 1) {
                            SidebarChannelRow(
                                channel: group.channel,
                                isSelected: group.channel?.id == state.effectiveSelectedChannelID,
                                isCollapsed: collapsedSidebarGroupIDs.contains(key),
                                canAddQuery: state.configs.count < QueryConfig.maxQueries,
                                onSelect: {
                                    guard let channel = group.channel else { return }
                                    state.setSelectedChannel(channel.id)
                                },
                                onToggleCollapse: { toggleSidebarGroup(key) },
                                onAddQuery: {
                                    guard let channel = group.channel else { return }
                                    addQuery(to: channel.id)
                                }
                            )
                                .background(GeometryReader { geometry in
                                    Color.clear.preference(
                                        key: SidebarRowFramePreference.self,
                                        value: ["header:\(key)": geometry.frame(in: .named("sidebarDrop"))]
                                    )
                                })
                                .overlay(alignment: .bottom) {
                                    // 見出しへのドロップ = グループ先頭への挿入なので、線は下辺に出す
                                    if draggingQueryID != nil, dropTargetID == "header:\(key)" {
                                        RoundedRectangle(cornerRadius: 1)
                                            .fill(Color.accentColor)
                                            .frame(height: 2)
                                    }
                                }
                            if !collapsedSidebarGroupIDs.contains(key) {
                                VStack(alignment: .leading, spacing: 1) {
                                    ForEach(group.configs) { config in
                                        SidebarRow(
                                            config: config,
                                            count: queryItems(config.id).count,
                                            isInSelectedChannel:
                                                group.channel?.id == state.effectiveSelectedChannelID,
                                            hostIssueMessage: hostIssueMessage(for: config),
                                            onSelect: { jumpToQuery(config) },
                                            onEdit: { openEditor(config.id) },
                                            onToggleVisibility: { toggleVisibility(config.id) }
                                        )
                                        // 子は親名の左端に揃える(テキスト左端=20+行pad8=28
                                        // =親のアイコン列14+間隔6の右)。包含はレールが語る
                                        .padding(.leading, 20)
                                        .opacity(draggingQueryID == config.id.uuidString ? 0.5 : 1)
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
                                // レールは親アイコンの中心(行pad8+アイコン列14の中央=15)
                                // から下ろす。子テキスト(28)との間隔は12。
                                // 選択中チャンネルのレールは濃く・わずかに太くする(選択の表現。背景色は使わない)。
                                // 太らせても中心x=15を保つようleadingで補正し、overlayなので文字位置は動かない
                                .overlay(alignment: .leading) {
                                    let isSelectedGroup =
                                        group.channel?.id == state.effectiveSelectedChannelID
                                    RoundedRectangle(cornerRadius: 1.5)
                                        .fill(isSelectedGroup
                                            ? AnyShapeStyle(.secondary)
                                            : AnyShapeStyle(.quaternary))
                                        .frame(width: isSelectedGroup ? 3 : 2)
                                        .padding(.leading, isSelectedGroup ? 13.5 : 14)
                                        .padding(.vertical, 3)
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
                    onBegin: { draggingQueryID = $0 },
                    onUpdate: { y in
                        dropTargetID = sidebarDropTarget(atY: y)
                        if let id = dropTargetID, let frame = sidebarRowFrames[id] {
                            dropAfterTarget = y >= frame.midY
                        }
                    },
                    onEnd: { y in
                        let dragged = draggingQueryID
                        draggingQueryID = nil
                        dropTargetID = nil
                        guard let dragged, let target = sidebarDropTarget(atY: y) else { return }
                        // 薄表示の解除を先に単独の描画パスでコミットしてから移動する。
                        // 元はLazyVStackの「移動と属性更新の同一パス落ち」対策だが、
                        // VStack化後もSwiftUIの構造変更と属性変更の合流を分けておく方が安全
                        Task { @MainActor in
                            moveQuery(draggedID: dragged, target: target)
                        }
                    }
                )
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
        .frame(width: sidebarWidth)
    }

    /// グループ開閉のトグル。状態は再起動後も維持する
    private func toggleSidebarGroup(_ key: String) {
        withAnimation(.easeOut(duration: 0.15)) {
            if !collapsedSidebarGroupIDs.insert(key).inserted {
                collapsedSidebarGroupIDs.remove(key)
            }
        }
        UserDefaults.standard.set(
            Array(collapsedSidebarGroupIDs),
            forKey: AppController.DefaultsKey.collapsedSidebarChannels
        )
    }

    /// クエリの取得元ホストに障害があれば、その注記メッセージを返す(行のアイコン表示用)
    private func hostIssueMessage(for config: QueryConfig) -> String? {
        state.snapshot?.hostIssues
            .first { $0.hostID == (config.hostID ?? GitHubHost.dotCom.id) }?
            .message
    }

    // MARK: - Pane resizing(各ペインが自分の幅を持ち、全体幅は導出する)

    private static let minWorkColumnWidth: CGFloat = 300
    private static let sidebarRange: ClosedRange<CGFloat> = 160...400
    private static let rightPaneRange: ClosedRange<CGFloat> = 260...700
    /// 導出される全体幅の上限(一覧の幅の上限として働く)
    private static let maxPopoverWidth: CGFloat = 1680

    /// 全体幅 = 各ペイン幅 + Divider(各1px)の合計。右ペインの開閉は
    /// ウィンドウ幅の増減として現れ、他ペインの幅には影響しない。
    /// 「全ペインが収まる」が構造的に成立するため、再クランプ処理は不要
    private var derivedPopoverWidth: CGFloat {
        sidebarWidth + 1 + workColumnWidth
            + (rightPaneVisible ? 1 + rightPaneWidth : 0)
    }

    /// パネル起動時の初期サイズ。sizingOptionsを空にしたNSHostingViewはfittingSizeを
    /// 返せないため、保存済みペイン幅から導出する(高さは本体の固定600。バナー分は
    /// 表示後にonGeometryChangeで追従する)
    static func initialPreferredSize() -> CGSize {
        let sidebar = storedWidth(forKey: AppController.DefaultsKey.sidebarWidth, default: 200)
        let work = initialWorkColumnWidth()
        let right = initialRightPaneVisible() ? 1 + initialRightPaneWidth() : 0
        return CGSize(width: sidebar + 1 + work + right, height: 600)
    }

    /// 保存値は丸めて読む。過去のバージョンが端数のまま永続化した幅を無害化する
    /// (小数ピクセルのペイン境界はレイアウトループの誘発条件。docs/freeze-diagnostics.md)
    private static func storedWidth(forKey key: String, default defaultValue: CGFloat) -> CGFloat {
        let value = UserDefaults.standard.double(forKey: key)
        return value > 0 ? value.rounded() : defaultValue
    }

    /// 未保存なら旧2ペイン(タイムライン・通知)の開閉状態から移行する。
    /// どちらかが開いていれば右ペインも開いた状態を引き継ぐ(旧通知のデフォルトはtrue)
    private static func initialRightPaneVisible() -> Bool {
        let defaults = UserDefaults.standard
        if let stored = defaults.object(forKey: AppController.DefaultsKey.rightPaneVisible) as? Bool {
            return stored
        }
        let notifications = defaults.object(
            forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true
        return notifications || defaults.bool(forKey: AppController.DefaultsKey.timelinePaneVisible)
    }

    /// 未保存なら旧通知列(旧デフォルトの表示ペイン)の幅を引き継ぐ
    private static func initialRightPaneWidth() -> CGFloat {
        let stored = UserDefaults.standard.double(forKey: AppController.DefaultsKey.rightPaneWidth)
        if stored > 0 { return CGFloat(stored).rounded() }
        return storedWidth(forKey: AppController.DefaultsKey.notificationColumnWidth, default: 390)
    }

    /// 旧モデル(全体幅 `popoverWidth` を保存し一覧が残り幅を取る)からの移行:
    /// 一覧幅が未保存なら、旧全体幅から他ペインを差し引いて逆算する
    private static func initialWorkColumnWidth() -> CGFloat {
        let defaults = UserDefaults.standard
        let stored = defaults.double(forKey: AppController.DefaultsKey.workColumnWidth)
        if stored > 0 { return CGFloat(stored).rounded() }
        let legacyTotal = defaults.double(forKey: AppController.DefaultsKey.popoverWidth)
        guard legacyTotal > 0 else { return 390 }
        let sidebar = storedWidth(forKey: AppController.DefaultsKey.sidebarWidth, default: 200)
        let notificationVisible = defaults.object(
            forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true
        let notification = notificationVisible
            ? storedWidth(forKey: AppController.DefaultsKey.notificationColumnWidth, default: 390) + 1
            : 0
        // 旧全体幅は右端のアイコンレール(40px + Divider)込みのレイアウトで保存されていた
        let work = CGFloat(legacyTotal) - sidebar - 1 - notification - 1 - 40
        return Swift.max(minWorkColumnWidth, work.rounded())
    }

    /// ドラッグ確定時にまとめて保存する(ドラッグ中の毎フレーム書き込みを避ける)
    private func commitPaneWidths() {
        let defaults = UserDefaults.standard
        defaults.set(Double(sidebarWidth), forKey: AppController.DefaultsKey.sidebarWidth)
        defaults.set(Double(workColumnWidth), forKey: AppController.DefaultsKey.workColumnWidth)
        defaults.set(Double(rightPaneWidth), forKey: AppController.DefaultsKey.rightPaneWidth)
    }

    private func endPaneDrag() {
        dragBaseWidths = nil
        commitPaneWidths()
    }

    /// サイドバー|一覧境界: 隣接2ペイン間で幅を転送する(ウィンドウ幅は不変)。
    /// dxは両ペインの許容範囲の積集合に絞る。
    /// ドラッグ量は整数ポイントに丸めてから適用する(基準値が整数なら結果も整数)。
    /// 小数ピクセルのペイン境界はAppKitのバッキング整列とSwiftUIレイアウトの
    /// 丸め不一致を生むため一般に避ける(docs/freeze-diagnostics.md)
    private func resizeSidebarBoundary(by dx: CGFloat) {
        let base = dragBaseWidths ?? (sidebarWidth, workColumnWidth)
        dragBaseWidths = base
        let delta = clamp(
            dx.rounded(),
            min: Self.sidebarRange.lowerBound - base.0,
            max: Swift.min(Self.sidebarRange.upperBound - base.0, base.1 - Self.minWorkColumnWidth)
        )
        sidebarWidth = base.0 + delta
        workColumnWidth = base.1 - delta
    }

    /// フィード|右ペイン境界: 隣接2ペイン間で幅を転送する(ウィンドウ幅は不変)
    private func resizeRightPaneBoundary(by dx: CGFloat) {
        let base = dragBaseWidths ?? (workColumnWidth, rightPaneWidth)
        dragBaseWidths = base
        let delta = clamp(
            dx.rounded(),
            min: Swift.max(Self.minWorkColumnWidth - base.0, base.1 - Self.rightPaneRange.upperBound),
            max: base.1 - Self.rightPaneRange.lowerBound
        )
        workColumnWidth = base.0 + delta
        rightPaneWidth = base.1 - delta
    }

    /// ウィンドウ左右端: 一覧の幅だけを増減する(ウィンドウ幅が変わる)
    private func resizeWorkColumn(by dx: CGFloat) {
        let base = dragBaseWidths ?? (workColumnWidth, 0)
        dragBaseWidths = base
        let otherPanesWidth = derivedPopoverWidth - workColumnWidth
        workColumnWidth = clamp(
            base.0 + dx.rounded(),
            min: Self.minWorkColumnWidth,
            max: Self.maxPopoverWidth - otherPanesWidth
        )
    }

    private func clamp(_ value: CGFloat, min lower: CGFloat, max upper: CGFloat) -> CGFloat {
        Swift.min(Swift.max(value, lower), Swift.max(lower, upper))
    }

    private func queryItems(_ id: UUID) -> [WorkItem] {
        state.snapshot?.queries.first { $0.id == id }?.items ?? []
    }

    // MARK: - Channel grouping(サイドバーは所属チャンネルごとにクエリをまとめる)

    /// 未所属グループのUserDefaultsキー・ドロップ判定用の識別子
    private static let unaffiliatedGroupKey = "unaffiliated"

    private static func groupKey(_ channel: ChannelConfig?) -> String {
        channel?.id.uuidString ?? unaffiliatedGroupKey
    }

    /// チャンネルごとの表示グループ。クエリの相対順は保存順を保つ。
    /// 空のチャンネルも出す(ドロップで所属させる先になる)。
    /// 削除済みチャンネルを参照するクエリは末尾のグループにまとめる
    private func channelGroups(_ configs: [QueryConfig]) -> [(channel: ChannelConfig?, configs: [QueryConfig])] {
        var groups: [(channel: ChannelConfig?, configs: [QueryConfig])] = state.channels.map { channel in
            (channel, configs.filter { $0.channelID == channel.id })
        }
        let knownIDs = Set(state.channels.map(\.id))
        let dangling = configs.filter { !knownIDs.contains($0.channelID) }
        if !dangling.isEmpty {
            groups.append((nil, dangling))
        }
        return groups
    }

    /// サイドバー行クリック: 対象クエリを展開して一覧の該当位置へスクロールする。
    /// 非表示クエリは表示に切り替えてからジャンプする(クリックが空振りしないように)。
    /// 選択外チャンネルのクエリは、先にそのチャンネルへ選択を切り替える(同上の理由)。
    private func jumpToQuery(_ config: QueryConfig) {
        if screen != .main { screen = .main }
        if config.channelID != state.effectiveSelectedChannelID,
           state.channels.contains(where: { $0.id == config.channelID }) {
            state.setSelectedChannel(config.channelID)
        }
        if !config.isVisible { toggleVisibility(config.id) }
        expandQuery(config.id)
        jumpTargetID = config.id.uuidString
    }

    /// 列ヘッダの警告クリック: クエリを展開してCI失敗中の先頭PRへスクロールする。
    private func jumpToFirstFailure(_ config: QueryConfig, items: [WorkItem]) {
        guard let failing = items.first(where: { $0.pullRequest?.isCIFailing == true }) else { return }
        expandQuery(config.id)
        jumpTargetID = failing.id
    }

    private func expandQuery(_ id: UUID) {
        guard collapsedQueryIDs.remove(id.uuidString) != nil else { return }
        UserDefaults.standard.set(Array(collapsedQueryIDs), forKey: AppController.DefaultsKey.collapsedQueries)
    }

    private func toggleVisibility(_ id: UUID) {
        var queries = QueryConfigStore().load()
        guard let index = queries.firstIndex(where: { $0.id == id }) else { return }
        queries[index].isVisible.toggle()
        QueryConfigStore().save(queries)
        state.configs = queries
    }

    /// チャンネル行の「+」からの追加。そのチャンネル所属で作成し、即エディタを開く
    private func addQuery(to channelID: UUID) {
        var queries = QueryConfigStore().load()
        guard queries.count < QueryConfig.maxQueries else { return }
        let new = QueryConfig(
            id: UUID(),
            name: "新しいクエリ",
            searchQuery: QueryForm().buildQuery(),
            channelID: channelID
        )
        queries.append(new)
        QueryConfigStore().save(queries)
        state.configs = queries
        openEditor(new.id)
    }

    // MARK: - Columns

    /// 左列: 単一のスクロール領域にクエリを設定順にグループ表示。
    /// フィードとアクティビティにまたがる共有バー。選択中チャンネルの名前を掲げ、
    /// 下の2ペインがまとめてこのチャンネルにスコープされていることを示す。
    /// 名前は14/semibold/primary — 配下の役割見出し(13/semibold/secondary)の一段上を
    /// サイズ・ウェイト・明度の三軸で作る。高さ38はサイドバー見出しと揃える(上端の帯を1本に)。
    /// 右端に右ペイン(アクティビティ)の開閉ボタンを置く(スコープ全体の操作なのでバーに属する)
    private var channelContextBar: some View {
        let channel = state.channels.first { $0.id == state.effectiveSelectedChannelID }
        return HStack(spacing: 6) {
            Image(systemName: channel?.symbolName ?? ChannelConfig.defaultSymbolName)
                .font(.system(size: 13))
                .foregroundStyle(.secondary)
            Text(channel?.name ?? "—")
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(.primary)
                .lineLimit(1)
            Spacer(minLength: 4)
            RightPaneToggleButton(isOn: rightPaneVisible) {
                withAnimation(.easeOut(duration: 0.15)) {
                    rightPaneVisible.toggle()
                }
                UserDefaults.standard.set(
                    rightPaneVisible,
                    forKey: AppController.DefaultsKey.rightPaneVisible
                )
            }
        }
        .padding(.horizontal, 14)
        .frame(height: 38)
    }

    /// フィード列。役割見出しは持たない — 文脈はチャンネルバーが掲げており、
    /// 主内容の列にラベルは不要(クエリグループ見出しから直接始める)。
    /// 列全体の件数も出さない — 各クエリ見出しに件数があり、複数クエリに
    /// 重複マッチしたアイテムを含む合計は誤解を招くため。
    private var workColumn: some View {
        workColumnScrollView
            .frame(width: workColumnWidth)
    }

    private var workColumnScrollView: some View {
        ScrollViewReader { proxy in
            ScrollView {
                // 通常のVStack。理由はサイドバーと同じ(SwiftUIのlivelock回避)。
                // 項目数はクエリ×アイテムで多くて数百のためVStackで十分
                VStack(alignment: .leading, spacing: 0) {
                    // チャンネル切替時のスクロールリセット先
                    Color.clear.frame(height: 0).id("feedTop")
                    let visibleConfigs = state
                        .queryConfigs(inChannel: state.effectiveSelectedChannelID)
                        .filter(\.isVisible)
                    if visibleConfigs.isEmpty {
                        Text("表示中のクエリがありません(チャンネル行の+で追加できます)")
                            .font(.system(size: 12))
                            .foregroundStyle(.tertiary)
                            .padding(12)
                    } else {
                        ForEach(visibleConfigs) { config in
                            queryGroup(config)
                        }
                    }
                }
                .padding(.horizontal, 6)
                .padding(.bottom, 12)
            }
            // チャンネル切替でフィードの中身が入れ替わるので、スクロール位置をトップへ戻す
            // (前のチャンネルの位置を引き継ぐと切替直後に何もない領域が見え得る)
            .onChange(of: state.selectedChannelID) { _, _ in
                guard jumpTargetID == nil else { return } // ジャンプ由来の切替はジャンプ先を優先
                proxy.scrollTo("feedTop", anchor: .top)
            }
            // initial: 設定画面からのジャンプでは列がこの後に現れるため、出現時にも判定する
            .onChange(of: jumpTargetID, initial: true) { _, target in
                guard let target else { return }
                // 折りたたみ展開・表示切り替えと同フレームだとレイアウト前なので1tick遅らせる
                Task { @MainActor in
                    // 2段スクロール: まずForEachのidentity(UUID)で対象付近へ寄せ、その後
                    // 目標の .id(String) で正確な位置へ寄せ直す。元はLazyVStackで未描画の
                    // 子のnested idが解決不能だった対策(記憶: popoverview-scrollto-lazyvstack)。
                    // VStack化後は不要だが、周辺の実レイアウト確定でズレる問題は残るため
                    // 収束ループとして残している
                    withAnimation(.easeOut(duration: 0.2)) {
                        if let queryID = UUID(uuidString: target) {
                            proxy.scrollTo(queryID, anchor: .top)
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
    }

    private func queryGroup(_ config: QueryConfig) -> some View {
        let querySnapshot = state.snapshot?.queries.first { $0.id == config.id }
        let items = querySnapshot?.items ?? []
        let isCollapsed = collapsedQueryIDs.contains(config.id.uuidString)

        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                // 行グリフと同じ幅18の列に載せて、開閉シェブロンとCIアイコンの中心を縦に揃える
                Image(systemName: "chevron.right")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.tertiary)
                    .rotationEffect(isCollapsed ? .zero : .degrees(90))
                    .frame(width: 18)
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
            // 並び替えはサイドバーのドラッグ(SidebarReorderHandle)で行う
            .onTapGesture { toggleCollapsed(config.id) }
            // 行(padding 10)とインセットを揃える
            .padding(.horizontal, 10)
            .padding(.top, 14)
            .padding(.bottom, 6)
            .id(config.id.uuidString)

            if let errorMessage = querySnapshot?.errorMessage {
                // ホスト障害は行動できない継続状態なので灯さない(色=要行動の原則。全体はバナーが案内する)。
                // 検索式不正はユーザーが直すものなので赤で示す(赤三角はCIジャンプ専用なのでアイコンは使わない)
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
                // 0件は見出しの件数表示で十分なので空文言は出さない(空クエリが場所を取らない)
                rows(of: items) { item in
                    itemRow(item)
                        .id(item.id)
                }
            }
        }
    }

    private func toggleCollapsed(_ id: UUID) {
        withAnimation(.easeOut(duration: 0.15)) {
            if !collapsedQueryIDs.insert(id.uuidString).inserted {
                collapsedQueryIDs.remove(id.uuidString)
            }
        }
        UserDefaults.standard.set(Array(collapsedQueryIDs), forKey: AppController.DefaultsKey.collapsedQueries)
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

    /// 挿入線を出す辺。moveQueryの挿入位置(対象行の上半分=前、下半分=後ろ)と
    /// 一致させる。ドラッグ中の行自身の上では出さない(ドロップしても動かないため)
    private func dropIndicatorEdge(for config: QueryConfig) -> Edge? {
        guard dropTargetID == config.id.uuidString,
              let dragging = draggingQueryID,
              dragging != dropTargetID else { return nil }
        return dropAfterTarget ? .bottom : .top
    }

    /// ドロップ先へ移動する。行へのドロップは前後に挿入し(対象行の上半分=前、下半分=後ろ)、
    /// グループをまたぐ場合は所属チャンネルも付け替える。グループ見出しへのドロップは
    /// そのグループの先頭に入れる(挿入線が見出しの下辺に出るのと一致させる)。
    /// 保存順は表示(チャンネルグループ)の平坦化順に揃え、一覧ペインも同じ順になる。
    /// 保存先は設定画面と同じstoreなので双方向に同期する。
    private func moveQuery(draggedID: String, target: String) {
        guard target != draggedID else { return }
        var queries = QueryConfigStore().load()
        guard let fromIndex = queries.firstIndex(where: { $0.id.uuidString == draggedID }) else { return }
        var moved = queries.remove(at: fromIndex)

        // ドラッグ対象を除いた表示順。この並びに挿入して保存順を表示順に揃える
        var rest = channelGroups(queries).flatMap(\.configs)
        let insertionIndex: Int
        if target.hasPrefix("header:") {
            let key = String(target.dropFirst("header:".count))
            // 見出しにチャンネルが見つからない(削除済みグループ)場合は所属を変えない
            moved.channelID = state.channels.first { $0.id.uuidString == key }?.id ?? moved.channelID
            insertionIndex = startIndex(ofGroup: key, in: queries)
        } else if let targetConfig = rest.first(where: { $0.id.uuidString == target }) {
            moved.channelID = resolvedChannelID(of: targetConfig) ?? moved.channelID
            let targetIndex = rest.firstIndex { $0.id.uuidString == target }!
            insertionIndex = dropAfterTarget ? targetIndex + 1 : targetIndex
        } else {
            return
        }

        rest.insert(moved, at: insertionIndex)
        QueryConfigStore().save(rest)
        state.configs = rest
    }

    /// グループ先頭の挿入位置(= 前方グループの件数の累計)。
    /// 見つからないグループ(空になった未所属など)は全体の末尾に落とす
    private func startIndex(ofGroup key: String, in configs: [QueryConfig]) -> Int {
        var position = 0
        for group in channelGroups(configs) {
            if Self.groupKey(group.channel) == key {
                return position
            }
            position += group.configs.count
        }
        return position
    }

    /// クエリの実効的な所属チャンネルid。削除済みチャンネルへの参照はnil(解決不能)
    private func resolvedChannelID(of config: QueryConfig) -> UUID? {
        guard state.channels.contains(where: { $0.id == config.channelID }) else { return nil }
        return config.channelID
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

    /// 右ペイン: アクティビティ(検知イベントの履歴)。開閉はフィード列ヘッダのボタンから。
    /// イベントはクエリ紐付けなので、クエリのチャンネル移動に過去の行も追従する
    private var rightPane: some View {
        let entries = state.timelineEntries(inChannel: state.effectiveSelectedChannelID)
        return VStack(spacing: 0) {
            zoneHeader(
                title: "アクティビティ",
                countText: nil
            ) {
                clearTimelineAccessory(count: entries.count)
            }
            activityList(entries)
        }
        .frame(width: rightPaneWidth)
    }

    /// アクティビティの一覧。選択中チャンネルにスコープされ、
    /// 複数クエリが同時に拾った同一イベントは1行に畳まれている
    private func activityList(_ entries: [TimelineEntry]) -> some View {
        ScrollView {
            // 通常のVStack。理由はサイドバー・フィードと同じ(SwiftUIのlivelock回避)。
            // タイムラインは上限200件(TimelineStore.maxEvents)なのでVStackで十分
            VStack(alignment: .leading, spacing: 0) {
                rows(of: entries, emptyText: "なし") { entry in
                    timelineRow(entry)
                }
            }
            .padding(.horizontal, 6)
            .padding(.bottom, 12)
        }
    }

    /// 履歴の消去は取り消せない操作なので、2段階クリックで確定する。
    /// 消えるのは選択中チャンネルの分だけ(他チャンネルの履歴は残る)。
    /// 確認状態は4秒で自動キャンセル。
    @ViewBuilder
    private func clearTimelineAccessory(count: Int) -> some View {
        if count > 0 {
            if confirmingClearTimeline {
                Button {
                    confirmingClearTimeline = false
                    controller.clearTimeline(inChannel: state.effectiveSelectedChannelID)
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
                RowIconButton(symbol: "trash", help: "このチャンネルの履歴を消去") {
                    confirmingClearTimeline = true
                }
            }
        }
    }

    /// タイムライン行: クリックで該当PR/issueをブラウザで開く。
    /// クエリ名は現在名で表示し、複数クエリが同時に拾ったイベントは併記になる。
    /// コメントイベントは取得済みの抜粋を1行で添える。
    private func timelineRow(_ entry: TimelineEntry) -> some View {
        let event = entry.event
        var metaParts = [meta(event.number.map { "\(event.repository)#\($0)" } ?? event.repository)]
        for queryName in entry.queryNames {
            metaParts.append(meta(queryName))
        }
        metaParts.append(relativeTime(event.occurredAt))
        return ItemRow(url: event.url) { _ in
            HStack(alignment: .top, spacing: 10) {
                timelineGlyph(event)
                VStack(alignment: .leading, spacing: 3) {
                    Text(Self.timelineKindLabel(event))
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                    titleText(event.title)
                    if let excerpt = event.commentExcerpt, !excerpt.isEmpty {
                        Text("\(event.commentAuthor.map { "\($0): " } ?? "")\(excerpt)")
                            .font(.system(size: 12))
                            .foregroundStyle(.tertiary)
                            .lineLimit(1)
                    }
                    metaLine(metaParts)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// 彩色は既存方針(色=要行動)に従う: CI失敗=赤、要修正=橙、承認=緑、他は灰。
    /// 通知由来はreasonごとのアイコン(通知行と同じ図像)を灰で出す
    @ViewBuilder
    private func timelineGlyph(_ event: TimelineEvent) -> some View {
        switch event.kind {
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
        case .newComment:
            glyph("bubble.left", style: AnyShapeStyle(.tertiary))
        case .notification:
            glyph(Self.reasonSymbol(event.reason ?? ""), style: AnyShapeStyle(.tertiary))
        }
    }

    /// macOS通知(Notifier)の文言と揃える(「承認されました」は行ラベルには長いので短縮)。
    /// 通知由来は主要reasonに専用ラベル、その他は「通知」
    static func timelineKindLabel(_ event: TimelineEvent) -> String {
        switch event.kind {
        case .newMatch: "追加"
        case .ciFailed: "CI失敗"
        case .ciRecovered: "CI回復"
        case .reviewApproved: "承認"
        case .changesRequested: "修正リクエスト"
        case .newComment: "コメント"
        case .notification:
            switch event.reason {
            case "mention", "team_mention": "メンション"
            case "review_requested": "レビュアー登録"
            case "assign": "アサイン"
            case "comment": "コメント"
            default: "通知"
            }
        }
    }


    // MARK: - Zone(固定ヘッダ + スクロール領域)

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

    /// 通知の種類を示すアイコン(色ではなく形で種類を伝える)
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

/// 行内の小さな操作アイコン。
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

/// フィード列ヘッダの右ペイン開閉ボタン。表示状態は濃淡で示す(表示中=濃、非表示=淡)。
private struct RightPaneToggleButton: View {
    let isOn: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: "sidebar.right")
                .font(.system(size: 13))
                .foregroundStyle(isOn ? AnyShapeStyle(.secondary) : AnyShapeStyle(.tertiary))
                .frame(width: 22, height: 22)
                .contentShape(RoundedRectangle(cornerRadius: 5))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 5)
        )
        .onHover { isHovering = $0 }
        .help(isOn ? "アクティビティを隠す" : "アクティビティを表示")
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

/// サイドバー最上位のチャンネル行。クリックで選択し、フィード・アクティビティの
/// 表示スコープをそのチャンネルに切り替える。ホバーで右端に「+」(クエリ追加)と
/// シェブロン(配下クエリの開閉)。折りたたみ中はシェブロンを非ホバーでも薄く残す
/// (クエリ0件のチャンネルと見分けるため。クエリ行の眼アイコンと同じ流儀)。
/// nilチャンネルは削除済みチャンネルを参照するクエリの受け皿(選択・追加は不可)。
private struct SidebarChannelRow: View {
    let channel: ChannelConfig?
    let isSelected: Bool
    let isCollapsed: Bool
    let canAddQuery: Bool
    let onSelect: () -> Void
    let onToggleCollapse: () -> Void
    let onAddQuery: () -> Void

    @State private var isHovering = false

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: channel?.symbolName ?? "questionmark.circle.dashed")
                .font(.system(size: 12))
                .foregroundStyle(isSelected ? AnyShapeStyle(.primary) : AnyShapeStyle(.secondary))
                .frame(width: 14)
            // 選択は背景ではなくウェイトと明度で示す(レールの濃さと合わせて「今ここ」を作る)。
            // 明暗の主役はグループ全体(配下クエリも一緒に沈む)なので、見出し単体はsecondaryで足りる
            Text(channel?.name ?? "不明なチャンネル")
                .font(.system(size: 13, weight: isSelected ? .semibold : .medium))
                .foregroundStyle(isSelected ? AnyShapeStyle(.primary) : AnyShapeStyle(.secondary))
                .lineLimit(1)
            Spacer(minLength: 4)
            if isHovering, canAddQuery, channel != nil {
                // 行のテキスト(13pt、行高約16pt)より背の高い要素を出すと、ホバーの
                // たびに行が縦に伸びて下の行がガタつく。SidebarRowの⚙/👁と同じく
                // グリフのみ(フレームなし)で行高に収める
                Button(action: onAddQuery) {
                    Image(systemName: "plus")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.secondary)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("このチャンネルにクエリを追加")
            }
            if isHovering || isCollapsed {
                // 開閉トグル(行クリック=選択と役割を分ける。内側Buttonが行タップより優先される)。
                // 折りたたみ中の非ホバー表示は状態表示なのでtertiaryまで落とす
                Button(action: onToggleCollapse) {
                    // 折りたたみ中は左向き(右端に置くコントロールなので「中身が仕舞われている」
                    // 側=行の内側を向ける)。展開中は下向き
                    Image(systemName: "chevron.left")
                        .font(.system(size: 10, weight: .semibold))
                        .foregroundStyle(isHovering ? AnyShapeStyle(.secondary) : AnyShapeStyle(.tertiary))
                        .rotationEffect(isCollapsed ? .zero : .degrees(-90))
                        .frame(width: 14)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help(isCollapsed ? "クエリを表示" : "クエリを隠す")
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .contentShape(Rectangle())
        // クリック=選択(内側のシェブロン/+ボタンが優先される)
        .onTapGesture(perform: onSelect)
        // 背景はホバーのみ(選択の表現はテキストとレールが担う)
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 6)
        )
        .onHover { isHovering = $0 }
    }
}

/// サイドバーのクエリ行。クリックで一覧の該当クエリへジャンプ、
/// ホバーで編集(⚙)と表示切り替え(👁)を出す。
/// 並び替えドラッグは行自身では扱わない(sidebar側のSidebarReorderHandleが担う)。
private struct SidebarRow: View {
    let config: QueryConfig
    let count: Int
    /// 選択中チャンネルの配下か。グループ全体の明暗で「今ここ」を示す
    /// (非選択グループはクエリごと一段沈む)
    let isInSelectedChannel: Bool
    /// 取得元ホストの障害注記(例: 「接続エラー(host)」)。非nilで控えめなアイコンを出す
    var hostIssueMessage: String?
    let onSelect: () -> Void
    let onEdit: () -> Void
    let onToggleVisibility: () -> Void

    @State private var isHovering = false

    private var titleStyle: AnyShapeStyle {
        if !config.isVisible { return AnyShapeStyle(.tertiary) }
        return isInSelectedChannel ? AnyShapeStyle(.primary) : AnyShapeStyle(.secondary)
    }

    var body: some View {
        HStack(spacing: 6) {
            Text(config.name)
                .font(.system(size: 14))
                .foregroundStyle(titleStyle)
                .lineLimit(1)
                // 幅200で切れる長い名前はツールチップで全文を示す
                .help(config.name)
            if let hostIssueMessage {
                // 障害は行動できない継続状態なので灯さない(色=要行動)。詳細はホバーで示す
                Image(systemName: "exclamationmark.triangle")
                    .font(.system(size: 10))
                    .foregroundStyle(.tertiary)
                    .help(hostIssueMessage)
            }
            Spacer(minLength: 4)
            if isHovering {
                Button(action: onEdit) {
                    Image(systemName: "gearshape")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .help("クエリ設定")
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
            } else if count > 0 {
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
struct InlineQueryEditor: View {
    let queryID: UUID
    var onDone: () -> Void

    @State private var queries: [QueryConfig] = []

    var body: some View {
        Group {
            if let index = queries.firstIndex(where: { $0.id == queryID }) {
                QueryEditorView(
                    query: $queries[index],
                    onDone: onDone,
                    onDelete: {
                        queries.removeAll { $0.id == queryID }
                        onDone()
                    }
                )
            } else {
                Text("クエリが見つかりません")
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .onAppear { queries = QueryConfigStore().load() }
        .onChange(of: queries) { _, newValue in QueryConfigStore().save(newValue) }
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

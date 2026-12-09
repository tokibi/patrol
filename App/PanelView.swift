import Core
import SwiftUI

/// デザイン方針: 「色は行動が必要なものにだけ灯る」
/// - 彩色は 失敗CI(赤) / 要修正(橙) / 承認(緑リング) のみ。成功・保留は灰色に沈める
/// - タイプスケール(基準14・比率1.2): コンテンツ主役14/medium(タイトル・サイドバー名)、
///   副13(抜粋・構造見出しはsemibold)、注釈12(メタ・件数・チップ)
/// - 階層はウェイトと不透明度で作る。列ヘッダはスクロール外の固定ゾーンに件数と警告を集約する
struct PanelView: View {
    let controller: AppController

    private var state: AppState { controller.state }

    enum Screen: Equatable {
        case main
        case settings
    }

    @State private var screen: Screen = .main
    @State private var editingQueryID: UUID?
    @State private var editingChannelID: UUID?
    @State private var jumpTargetID: String?
    @State private var activityVisible: Bool = Self.initialActivityVisible()
    @State private var sidebarWidth: CGFloat = Self.storedWidth(
        forKey: AppController.DefaultsKey.sidebarWidth, default: Metrics.sidebarDefaultWidth
    )
    @State private var feedWidth: CGFloat = Self.initialFeedWidth()
    @State private var activityWidth: CGFloat = Self.initialActivityWidth()
    /// 境界ドラッグ開始時点の隣接ペイン幅のペア(転送の基準値)。ドラッグ確定でnilに戻す
    @State private var dragBaseWidths: (CGFloat, CGFloat)?

    var body: some View {
        ZStack {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .top, spacing: 0) {
                    // サイドバーはchrome色の外周にそのまま乗る(独自の面や枠は持たない)。
                    // 選択チャンネルの中身(フィード+アクティビティ)のみがカードとして浮く
                    SidebarView(
                        state: state,
                        isSettingsSelected: screen == .settings,
                        onToggleSettings: { screen = screen == .settings ? .main : .settings },
                        onRefresh: { controller.refreshNow() },
                        onAddChannel: { addChannel() },
                        onAddQuery: { addQuery(to: $0) },
                        onEditChannel: { openChannelEditor($0) },
                        onEditQuery: { openEditor($0) },
                        onJumpToQuery: { jumpToQuery($0) }
                    )
                    .frame(width: sidebarWidth)
                    // サイドバー|カード境界: chromeの帯そのものがリサイズハンドル面。
                    // chromeの色差が既にサイドバーの終わりを示すため、見えるDividerは置かない
                    Color.clear
                        .frame(width: Metrics.cardInset)
                        .overlay {
                            WidthDragHandle(
                                onDrag: { resizeSidebarBoundary(by: $0) },
                                onCommit: endPaneDrag
                            )
                        }
                    rightColumn
                }
                // 上端も chrome の帯で囲む(右・下と対称。カードもサイドバーも
                // ここで一緒に押し下がるため、両ヘッダ("クエリ" と ChannelNameHeader)は
                // 同じ y 位置から始まる)
                .padding(.top, Metrics.cardInset)
                // ScrollViewの理想高さは0になるため固定高さが必要
                // (コンテンツが自己サイズを決め、パネルのフレームがそれに追従する)。
                // 上のcardInsetは frame の内側に入るため、パネル全体の高さは contentHeight のまま
                .frame(height: Metrics.contentHeight)
            }
            if let queryID = editingQueryID {
                editorDialog(queryID)
            }
            if let channelID = editingChannelID {
                channelEditorDialog(channelID)
            }
            // フッタ廃止後も⌘Qで終了できるようにする(見えないボタン)
            Button("") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q", modifiers: .command)
                .opacity(0)
                .frame(width: 0, height: 0)
                .accessibilityHidden(true)
        }
        .frame(width: derivedPanelWidth)
        // ウィンドウ左右端の不可視ハンドルでフィードの幅を増減する(パネルのフレームは
        // onGeometryChange経由でコンテンツサイズに追従するため、ルートの幅を変えれば
        // ウィンドウごと変わる)
        .overlay(alignment: .leading) {
            WidthDragHandle(onDrag: { resizeFeed(by: -$0) }, onCommit: endPaneDrag)
                .frame(width: Metrics.edgeHandleWidth)
        }
        .overlay(alignment: .trailing) {
            WidthDragHandle(onDrag: { resizeFeed(by: $0) }, onCommit: endPaneDrag)
                .frame(width: Metrics.edgeHandleWidth)
        }
        // 外周(サイドバー・chrome帯)のbg。中央のカードはpanelBackgroundを自前で敷く
        .background(Color.chromeBackground)
        // UI文言は日本語ハードコードのため、相対時刻などのロケール依存文字列も日本語に固定する
        .environment(\.locale, Locale(identifier: "ja_JP"))
        #if DEBUG
        // UI検証用: ホバー⚙のクリック合成ができない環境でダイアログの描画をスナップショット
        // 確認するため、指定名のチャンネルの設定ダイアログを開く。objectにチャンネル名を渡す
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.Patrol.debug.editChannel"))
                .receive(on: DispatchQueue.main)
        ) { note in
            guard let name = note.object as? String,
                  let channel = state.channels.first(where: { $0.name == name })
            else { return }
            openChannelEditor(channel.id)
        }
        // UI検証用: 指定名のクエリのエディタを開く(同上の理由)。objectにクエリ名を渡す
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.Patrol.debug.editQuery"))
                .receive(on: DispatchQueue.main)
        ) { note in
            guard let name = note.object as? String,
                  let config = state.configs.first(where: { $0.name == name })
            else { return }
            openEditor(config.id)
        }
        #endif
    }

    /// 右カラム: カードのみを内包する。以前は上部chrome帯(ChannelBar)を持っていたが、
    /// チャンネル名とアクティビティのラベルはカード内の各列固定ヘッダへ移した。
    /// カードは上端まで伸び、Feed列は`ChannelNameHeader`、Activity列は`ActivityView.header`が
    /// それぞれ`Metrics.barHeight`の固定ヘッダを持つ
    @ViewBuilder
    private var rightColumn: some View {
        card
            .padding(.trailing, Metrics.cardInset)
            .padding(.bottom, Metrics.cardInset)
    }

    @ViewBuilder
    private var card: some View {
        Group {
            if screen == .settings {
                settingsPane
            } else {
                HStack(alignment: .top, spacing: 0) {
                    // Feed列 = 固定ヘッダ(ChannelNameHeader)+ スクロール本体(FeedView)
                    VStack(spacing: 0) {
                        ChannelNameHeader(
                            channel: state.channels.first { $0.id == state.effectiveSelectedChannelID },
                            queryCount: channelSummary.queries,
                            itemCount: channelSummary.items,
                            showsActivityToggle: !activityVisible,
                            onToggleActivity: toggleActivity
                        )
                        FeedView(state: state, jumpTargetID: $jumpTargetID)
                    }
                    .frame(width: feedWidth)
                    if activityVisible {
                        ResizableDivider(
                            onDrag: { resizeActivityBoundary(by: $0) },
                            onCommit: endPaneDrag
                        )
                        // Activity列 = タブと操作を内包する固定ヘッダ + スクロール本体。
                        // 開閉トグルもヘッダに持つため、ここではハンドラのみ渡す
                        ActivityView(controller: controller, onToggleActivity: toggleActivity)
                            .frame(width: activityWidth)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.panelBackground, in: RoundedRectangle(cornerRadius: Radius.card))
    }

    private func toggleActivity() {
        withAnimation(Motion.standard) { activityVisible.toggle() }
        UserDefaults.standard.set(activityVisible, forKey: AppController.DefaultsKey.activityVisible)
    }

    /// 選択中チャンネルに属するクエリの数と、そこに含まれるユニークなアイテム件数。
    /// itemCount は menubar badge と同じ算法(複数クエリの同一アイテムは1件に畳む)
    private var channelSummary: (queries: Int, items: Int) {
        let channelID = state.effectiveSelectedChannelID
        let queries = state.queryConfigs(inChannel: channelID)
        let itemsByQueryID = Dictionary(
            (state.snapshot?.queries ?? []).map { ($0.id, $0.items) },
            uniquingKeysWith: { first, _ in first }
        )
        let itemIDs = Set(queries.flatMap { itemsByQueryID[$0.id] ?? [] }.map(\.id))
        return (queries.count, itemIDs.count)
    }

    // MARK: - Editor dialogs(同一ウィンドウ内のモーダル。シートはパネルごと閉じてしまう)

    /// パネル内モーダルの共通枠(薄暗い背景+タイトル行+閉じる)。背景クリックでも閉じる
    private func dialog<Content: View>(
        title: String,
        height: CGFloat,
        onClose: @escaping () -> Void,
        @ViewBuilder content: () -> Content
    ) -> some View {
        ZStack {
            Color.black.opacity(0.25)
                .contentShape(Rectangle())
                .onTapGesture(perform: onClose)
            VStack(spacing: 0) {
                HStack {
                    Text(title)
                        .font(.heading)
                        .foregroundStyle(Color.textSecondary)
                    Spacer()
                    FooterIconButton(symbol: "xmark", help: "閉じる", action: onClose)
                        .keyboardShortcut(.cancelAction)
                }
                .padding(.leading, 16)
                .padding(.trailing, 10)
                .padding(.vertical, 8)
                Divider()
                content()
                    .frame(height: height)
            }
            .frame(width: 480)
            .background(Color.panelBackground, in: RoundedRectangle(cornerRadius: Radius.dialog))
            .overlay(RoundedRectangle(cornerRadius: Radius.dialog).strokeBorder(.separator, lineWidth: 1))
            .shadow(color: .black.opacity(0.25), radius: 24, y: 8)
        }
        .transition(.opacity.combined(with: .scale(scale: 0.97)))
    }

    private func openEditor(_ id: UUID) {
        withAnimation(Motion.standard) {
            editingQueryID = id
        }
    }

    private func closeEditor() {
        withAnimation(Motion.standard) {
            editingQueryID = nil
        }
        state.configs = QueryConfigStore().load()
        // 検索式変更・新規クエリのアイテムを次のtickを待たずに取得する
        controller.refreshNow()
    }

    private func editorDialog(_ queryID: UUID) -> some View {
        dialog(title: "クエリ設定", height: 480, onClose: closeEditor) {
            InlineQueryEditor(queryID: queryID, onDone: closeEditor)
        }
    }

    private func openChannelEditor(_ id: UUID) {
        withAnimation(Motion.standard) {
            editingChannelID = id
        }
    }

    private func closeChannelEditor() {
        withAnimation(Motion.standard) {
            editingChannelID = nil
        }
        // チャンネル削除で所属クエリが移動先へ付け替わるため、次のtickを待たずサイドバーへ反映する
        state.configs = QueryConfigStore().load()
    }

    private func channelEditorDialog(_ channelID: UUID) -> some View {
        dialog(title: "チャンネル設定", height: 440, onClose: closeChannelEditor) {
            InlineChannelEditor(
                channelID: channelID,
                onChanged: { controller.reloadChannels() },
                onDone: closeChannelEditor
            )
        }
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
                    .font(.inlineIcon)
                    .foregroundStyle(Color.textSecondary)
                Text("設定")
                    .font(.heading)
                    .foregroundStyle(Color.textSecondary)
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

    // MARK: - Sidebar actions(サイドバーからの操作の受け皿。チャンネル切替を伴うため親が担う)

    /// サイドバー見出しの「+」からの追加。作成して即設定ダイアログを開く(クエリ追加と同じ流儀)
    private func addChannel() {
        var channels = ChannelConfigStore().load()
        let new = ChannelConfig(id: UUID(), name: "新しいチャンネル")
        channels.append(new)
        ChannelConfigStore().save(channels)
        controller.reloadChannels()
        openChannelEditor(new.id)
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

    /// サイドバー行クリック: 対象クエリを展開して一覧の該当位置へスクロールする。
    /// 選択外チャンネルのクエリは、先にそのチャンネルへ選択を切り替える(同上の理由)。
    /// 折りたたみ解除はフィードがjumpTargetIDのonChangeで行う(ここでは呼ばない)。
    private func jumpToQuery(_ config: QueryConfig) {
        if screen != .main { screen = .main }
        if config.channelID != state.effectiveSelectedChannelID,
           state.channels.contains(where: { $0.id == config.channelID }) {
            state.setSelectedChannel(config.channelID)
        }
        jumpTargetID = config.id.uuidString
    }

    // MARK: - Pane resizing(各ペインが自分の幅を持ち、全体幅は導出する)

    /// 全体幅 = 各ペイン幅 + サイドバー|カード間のchrome帯 + カード右のchrome余白
    /// + (フィード|アクティビティ間のDivider1px)。
    /// アクティビティの開閉はウィンドウ幅の増減として現れ、他ペインの幅には影響しない
    private var derivedPanelWidth: CGFloat {
        sidebarWidth + Metrics.cardInset + feedWidth
            + (activityVisible ? 1 + activityWidth : 0)
            + Metrics.cardInset
    }

    /// パネル起動時の初期サイズ。sizingOptionsを空にしたNSHostingViewはfittingSizeを
    /// 返せないため、保存済みペイン幅から導出する(高さは本体の固定Metrics.contentHeight。
    /// バナー分は表示後にonGeometryChangeで追従する)
    static func initialPreferredSize() -> CGSize {
        let sidebar = storedWidth(forKey: AppController.DefaultsKey.sidebarWidth, default: Metrics.sidebarDefaultWidth)
        let feed = initialFeedWidth()
        let activity = initialActivityVisible() ? 1 + initialActivityWidth() : 0
        let width = sidebar + Metrics.cardInset + feed + activity + Metrics.cardInset
        return CGSize(width: width, height: Metrics.contentHeight)
    }

    /// 保存値は丸めて読み込み、過去のバージョンが端数のまま永続化した幅を無害化する
    /// (小数ピクセルのペイン境界はレイアウトループの誘発条件。docs/freeze-diagnostics.md)
    private static func storedWidth(forKey key: String, default defaultValue: CGFloat) -> CGFloat {
        let value = UserDefaults.standard.double(forKey: key)
        return value > 0 ? value.rounded() : defaultValue
    }

    /// 未保存の場合は、旧2ペイン(タイムライン・通知)の開閉状態から移行する。
    /// どちらかが開いている場合は、右ペイン(アクティビティ)も開いた状態を引き継ぐ(旧通知のデフォルトはtrue)
    private static func initialActivityVisible() -> Bool {
        let defaults = UserDefaults.standard
        if let stored = defaults.object(forKey: AppController.DefaultsKey.activityVisible) as? Bool {
            return stored
        }
        let notifications = defaults.object(
            forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true
        return notifications || defaults.bool(forKey: AppController.DefaultsKey.timelinePaneVisible)
    }

    /// 未保存の場合は、旧通知列(旧デフォルトの表示ペイン)の幅を引き継ぐ
    private static func initialActivityWidth() -> CGFloat {
        let stored = UserDefaults.standard.double(forKey: AppController.DefaultsKey.activityWidth)
        if stored > 0 { return CGFloat(stored).rounded() }
        return storedWidth(
            forKey: AppController.DefaultsKey.notificationColumnWidth, default: Metrics.activityDefaultWidth
        )
    }

    /// 旧モデル(全体幅 `popoverWidth` を保存し一覧が残り幅を取る)からの移行:
    /// フィード幅が未保存の場合は、旧全体幅から他ペインを差し引いて逆算する
    private static func initialFeedWidth() -> CGFloat {
        let defaults = UserDefaults.standard
        let stored = defaults.double(forKey: AppController.DefaultsKey.feedWidth)
        if stored > 0 { return CGFloat(stored).rounded() }
        let legacyTotal = defaults.double(forKey: AppController.DefaultsKey.popoverWidth)
        guard legacyTotal > 0 else { return Metrics.feedDefaultWidth }
        let sidebar = storedWidth(forKey: AppController.DefaultsKey.sidebarWidth, default: Metrics.sidebarDefaultWidth)
        let notificationVisible = defaults.object(
            forKey: AppController.DefaultsKey.notificationsPaneVisible) as? Bool ?? true
        let notification = notificationVisible
            ? storedWidth(
                forKey: AppController.DefaultsKey.notificationColumnWidth, default: Metrics.activityDefaultWidth
            ) + 1
            : 0
        // 旧全体幅は右端のアイコンレール(40px + Divider)込みのレイアウトで保存されていた
        let feed = CGFloat(legacyTotal) - sidebar - 1 - notification - 1 - 40
        return Swift.max(Metrics.feedMinWidth, feed.rounded())
    }

    /// ドラッグ中の毎フレーム書き込みを避けるため、ドラッグ確定時にまとめて保存する
    private func commitPaneWidths() {
        let defaults = UserDefaults.standard
        defaults.set(Double(sidebarWidth), forKey: AppController.DefaultsKey.sidebarWidth)
        defaults.set(Double(feedWidth), forKey: AppController.DefaultsKey.feedWidth)
        defaults.set(Double(activityWidth), forKey: AppController.DefaultsKey.activityWidth)
    }

    private func endPaneDrag() {
        dragBaseWidths = nil
        commitPaneWidths()
    }

    /// サイドバー|フィード境界: 隣接2ペイン間で幅を転送する(ウィンドウ幅は不変)。
    /// dxは両ペインの許容範囲の積集合に絞る。
    /// ドラッグ量は整数ポイントに丸めてから適用する(基準値が整数なら結果も整数)。
    /// 小数ピクセルのペイン境界はAppKitのバッキング整列とSwiftUIレイアウトの
    /// 丸め不一致を生むため一般に避ける(docs/freeze-diagnostics.md)
    private func resizeSidebarBoundary(by dx: CGFloat) {
        let base = dragBaseWidths ?? (sidebarWidth, feedWidth)
        dragBaseWidths = base
        let delta = clamp(
            dx.rounded(),
            min: Metrics.sidebarWidthRange.lowerBound - base.0,
            max: Swift.min(Metrics.sidebarWidthRange.upperBound - base.0, base.1 - Metrics.feedMinWidth)
        )
        sidebarWidth = base.0 + delta
        feedWidth = base.1 - delta
    }

    /// フィード|アクティビティ境界: 隣接2ペイン間で幅を転送する(ウィンドウ幅は不変)
    private func resizeActivityBoundary(by dx: CGFloat) {
        let base = dragBaseWidths ?? (feedWidth, activityWidth)
        dragBaseWidths = base
        let delta = clamp(
            dx.rounded(),
            min: Swift.max(Metrics.feedMinWidth - base.0, base.1 - Metrics.activityWidthRange.upperBound),
            max: base.1 - Metrics.activityWidthRange.lowerBound
        )
        feedWidth = base.0 + delta
        activityWidth = base.1 - delta
    }

    /// ウィンドウ左右端: フィードの幅のみを増減する(ウィンドウ幅が変わる)
    private func resizeFeed(by dx: CGFloat) {
        let base = dragBaseWidths ?? (feedWidth, 0)
        dragBaseWidths = base
        let otherPanesWidth = derivedPanelWidth - feedWidth
        feedWidth = clamp(
            base.0 + dx.rounded(),
            min: Metrics.feedMinWidth,
            max: Metrics.maxPanelWidth - otherPanesWidth
        )
    }

    private func clamp(_ value: CGFloat, min lower: CGFloat, max upper: CGFloat) -> CGFloat {
        Swift.min(Swift.max(value, lower), Swift.max(lower, upper))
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
                    .foregroundStyle(Color.textSecondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .onAppear { queries = QueryConfigStore().load() }
        .onChange(of: queries) { _, newValue in QueryConfigStore().save(newValue) }
    }
}

/// storeを直接編集するインライン版チャンネルエディタ(サイドバーのチャンネル行⚙・
/// 見出し「+」から開く。チャンネル設定の唯一の入口)。どのチャンネルも削除でき、
/// 0件も許容する(メニューバーはフォールバックアイコンになる)。所属クエリが無い場合は
/// クエリエディタと同じ2段階確認で削除し、ある場合は移動先チャンネルを選択させてから削除する。
/// 所属先の無いクエリはどのチャンネルにも表示されなくなるため、移動先にできる他チャンネルが
/// 無い場合は削除できない(クエリを宙に浮かせない)。
struct InlineChannelEditor: View {
    let channelID: UUID
    /// 保存のたびに呼ばれる(親がメニューバーのセグメント・サイドバーへ即反映する)
    var onChanged: () -> Void
    var onDone: () -> Void

    private let store = ChannelConfigStore()
    private let queryStore = QueryConfigStore()
    @State private var channels: [ChannelConfig] = []
    /// このチャンネルに所属するクエリの件数(削除時の移動対象)
    @State private var memberCount = 0
    /// 削除の1段階目(移動先の選択中)
    @State private var isChoosingDestination = false
    @State private var destinationID: UUID?

    /// 所属クエリの移動先にできるチャンネル(削除するチャンネル以外)
    private var destinations: [ChannelConfig] {
        channels.filter { $0.id != channelID }
    }

    var body: some View {
        Group {
            if let index = channels.firstIndex(where: { $0.id == channelID }) {
                editor(at: index)
            } else {
                Text("チャンネルが見つかりません")
                    .foregroundStyle(Color.textSecondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .onAppear {
            channels = store.load()
            memberCount = queryStore.load().filter { $0.channelID == channelID }.count
        }
        .onChange(of: channels) { _, newValue in
            guard newValue != store.load() else { return }
            store.save(newValue)
            onChanged()
        }
        #if DEBUG
        // UI検証用: クリック合成ができない環境でフッタの描画をスナップショット確認するため、
        // 削除の移動先選択を開く。objectに移動先チャンネル名を渡すと選択済みにする
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.Patrol.debug.armChannelDelete"))
                .receive(on: DispatchQueue.main)
        ) { note in
            isChoosingDestination = true
            destinationID = (note.object as? String).flatMap { name in
                destinations.first { $0.name == name }?.id
            }
        }
        // UI検証用: 「移動して削除」と同じ削除処理を実行する
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.Patrol.debug.confirmChannelDelete"))
                .receive(on: DispatchQueue.main)
        ) { _ in
            deleteChannel()
        }
        #endif
    }

    private func editor(at index: Int) -> some View {
        VStack(spacing: 0) {
            Form {
                Section {
                    TextField("名前", text: $channels[index].name)
                    LabeledContent("アイコン") {
                        SymbolPalettePicker(selection: $channels[index].symbolName)
                    }
                    Toggle("メニューバーに表示", isOn: $channels[index].showsInMenuBar)
                    Toggle("新しくマッチしたら通知", isOn: $channels[index].notifyOnNewMatch)
                    Toggle("チェック失敗・回復で通知", isOn: $channels[index].notifyOnCIChange)
                    Toggle("承認・要修正で通知", isOn: $channels[index].notifyOnReviewDecision)
                    Toggle("新しいコメントで通知", isOn: $channels[index].notifyOnNewComment)
                }
            }
            .formStyle(.grouped)
            // grouped Formの規定背景はpanelBackgroundと別色で、ダイアログのヘッダ・フッタ
            // だけ沈んで見える継ぎ目になるため透過する(セクションのカード面は残る)
            .scrollContentBackground(.hidden)
            footer
                .padding(12)
        }
    }

    @ViewBuilder
    private var footer: some View {
        HStack {
            if isChoosingDestination {
                Text("クエリ\(memberCount)件の移動先")
                    .font(.supportText)
                    .foregroundStyle(Color.textSecondary)
                    // 「削除...」の文字(カプセルの内側余白8pt)とFormのカード左端に揃える
                    .padding(.leading, 8)
                Picker("移動先", selection: $destinationID) {
                    Text("選択してください").tag(UUID?.none)
                    ForEach(destinations) { channel in
                        Text(channel.name).tag(Optional(channel.id))
                    }
                }
                .labelsHidden()
                .fixedSize()
                Spacer()
                Button("キャンセル") {
                    isChoosingDestination = false
                    destinationID = nil
                }
                Button(action: deleteChannel) {
                    DestructiveButtonLabel(title: "移動して削除", emphasized: true)
                }
                .buttonStyle(.plain)
                .disabled(destinationID == nil)
                .help(destinationID == nil
                      ? "移動先を選択すると削除できます"
                      : "所属クエリを移動してから、このチャンネルを削除")
            } else {
                if memberCount == 0 {
                    DeleteConfirmButton(help: "このチャンネルを削除", onConfirm: deleteChannel)
                } else {
                    Button {
                        isChoosingDestination = true
                    } label: {
                        DestructiveButtonLabel(title: "削除...")
                    }
                    .buttonStyle(.plain)
                    .disabled(destinations.isEmpty)
                    .help(destinations.isEmpty
                          ? "所属クエリの移動先にできるチャンネルがないため削除できません"
                          : "このチャンネルを削除(所属クエリは移動先を選択して移動します)")
                }
                Spacer()
                Button("完了") { onDone() }
                    .keyboardShortcut(.defaultAction)
            }
        }
    }

    /// onChangeはビュー破棄と重なるため、削除ではonChangeを待たず、閉じる前に保存・反映まで済ませる。
    /// 所属先の無いクエリを作らないよう、所属クエリはチャンネルより先に移動先へ付け替える
    private func deleteChannel() {
        let queries = queryStore.load()
        if queries.contains(where: { $0.channelID == channelID }) {
            guard let destinationID else { return }
            queryStore.save(queries.reassigningChannel(from: channelID, to: destinationID))
        }
        channels.removeAll { $0.id == channelID }
        store.save(channels)
        onChanged()
        onDone()
    }
}

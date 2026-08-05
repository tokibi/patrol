import Core
import SwiftUI

/// フィード: 中央ペイン。選択中チャンネル配下の全クエリ結果を、設定順のクエリグループで
/// 単一スクロールに表示する。役割見出しは持たない — 文脈はチャンネルバーが掲げており、
/// 主内容の列にラベルは不要(クエリ見出しから直接始める)。
/// 列全体の件数も出さない — 各クエリ見出しに件数があり、複数クエリに
/// 重複マッチしたアイテムを含む合計は誤解を招くため。
/// グループ境界は見出しから右端まで伸びる罫線が示す。行間のDividerはこの列では使わない —
/// 線の意味を「グループ境界」と一対一にするため(行区切りの線が混在すると、スクロール中に
/// 境界の線が行の線に紛れる)。行の区切りは余白と、行頭グリフ・タイトルのリズムが担う。
/// 経緯はsystem.md。
struct FeedView: View {
    let state: AppState
    /// ジャンプ先(クエリのuuidString、またはアイテムid)。サイドバーやクエリ見出しの警告が
    /// 設定し、スクロールが収束したらフィードがnilへ戻す
    @Binding var jumpTargetID: String?

    @State private var collapsedQueryIDs: Set<String> = Set(
        UserDefaults.standard.stringArray(forKey: AppController.DefaultsKey.collapsedQueries) ?? []
    )
    /// check一覧を展開中のPR(セッション内のみ保持)。同一PRが複数クエリに出る場合は揃って開く
    @State private var expandedCheckPRIDs: Set<String> = []

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                // 通常のVStack。LazyVStackは macOS 26.5 でスクロールバーのknobドラッグ中に
                // livelockを起こす(docs/freeze-diagnostics.md)。
                // 項目数はクエリ×アイテムで多くて数百のためVStackで十分
                VStack(alignment: .leading, spacing: 0) {
                    // チャンネル切替時のスクロールリセット先
                    Color.clear.frame(height: 0).id("feedTop")
                    let visibleConfigs = state
                        .queryConfigs(inChannel: state.effectiveSelectedChannelID)
                        .filter(\.isVisible)
                    if visibleConfigs.isEmpty {
                        Text(state.channels.isEmpty
                            ? "チャンネルがありません(サイドバー上部の+で追加できます)"
                            : "表示中のクエリがありません(チャンネル行の+で追加できます)")
                            .font(.annotation)
                            .foregroundStyle(Color.textTertiary)
                            .padding(12)
                    } else {
                        ForEach(visibleConfigs) { config in
                            queryGroup(config)
                        }
                    }
                }
                .padding(.horizontal, Metrics.listInset)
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
                // クエリへのジャンプは折りたたみを先に解除する(クリックが空振りしないように)
                if let queryID = UUID(uuidString: target) {
                    expandQuery(queryID)
                }
                // 折りたたみ展開・表示切り替えと同フレームだとレイアウト前なので1tick遅らせる
                Task { @MainActor in
                    // 2段スクロール: まずForEachのidentity(UUID)で対象付近へ寄せ、その後
                    // 目標の .id(String) で正確な位置へ寄せ直す。元はLazyVStackで未描画の
                    // 子のnested idが解決不能だった対策(記憶: popoverview-scrollto-lazyvstack)。
                    // VStack化後は不要だが、周辺の実レイアウト確定でズレる問題は残るため
                    // 収束ループとして残している
                    withAnimation(Motion.scroll) {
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
                        withAnimation(Motion.standard) {
                            proxy.scrollTo(target, anchor: .top)
                        }
                    }
                    jumpTargetID = nil
                }
            }
        }
        #if DEBUG
        // UI検証用: 選択中チャンネル先頭のcheck持ちPRの展開をトグルする
        // (クリック合成ができない環境でcheck一覧の描画をスナップショット確認するため)
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.GHMenubar.debug.toggleFirstChecks"))
                .receive(on: DispatchQueue.main)
        ) { _ in
            let items = state
                .queryConfigs(inChannel: state.effectiveSelectedChannelID)
                .filter(\.isVisible)
                .flatMap { config in
                    state.snapshot?.queries.first { $0.id == config.id }?.items ?? []
                }
            guard let pr = items.compactMap(\.pullRequest).first(where: { !$0.checks.isEmpty })
            else { return }
            toggleChecks(pr.id)
        }
        // UI検証用: 指定名のクエリへジャンプする(サイドバー行クリックの合成ができない環境で
        // スクロール追従の文脈表示を検証するため)。objectにクエリ名を渡す
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.GHMenubar.debug.jumpToQuery"))
                .receive(on: DispatchQueue.main)
        ) { note in
            guard let name = note.object as? String,
                  let config = state
                      .queryConfigs(inChannel: state.effectiveSelectedChannelID)
                      .filter(\.isVisible)
                      .first(where: { $0.name == name })
            else { return }
            jumpTargetID = config.id.uuidString
        }
        #endif
    }

    private func queryGroup(_ config: QueryConfig) -> QueryGroup {
        let querySnapshot = state.snapshot?.queries.first { $0.id == config.id }
        // ホスト障害は行動できない継続状態なので灯さない(色=要行動の原則。全体はバナーが案内する)。
        // 検索式不正はユーザーが直すものなので赤で示す
        let isHostIssue = state.snapshot?.hostIssues
            .contains { $0.hostID == config.hostID ?? GitHubHost.dotCom.id } ?? false
        return QueryGroup(
            config: config,
            items: querySnapshot?.items ?? [],
            errorMessage: querySnapshot?.errorMessage,
            isHostIssue: isHostIssue,
            isCollapsed: collapsedQueryIDs.contains(config.id.uuidString),
            expandedCheckPRIDs: expandedCheckPRIDs,
            onToggleCollapse: { toggleCollapsed(config.id) },
            onJumpToFirstFailure: { jumpToFirstFailure(config) },
            onToggleChecks: { toggleChecks($0) }
        )
    }

    private func toggleCollapsed(_ id: UUID) {
        withAnimation(Motion.standard) {
            if !collapsedQueryIDs.insert(id.uuidString).inserted {
                collapsedQueryIDs.remove(id.uuidString)
            }
        }
        UserDefaults.standard.set(
            Array(collapsedQueryIDs), forKey: AppController.DefaultsKey.collapsedQueries
        )
    }

    private func expandQuery(_ id: UUID) {
        guard collapsedQueryIDs.remove(id.uuidString) != nil else { return }
        UserDefaults.standard.set(
            Array(collapsedQueryIDs), forKey: AppController.DefaultsKey.collapsedQueries
        )
    }

    /// クエリ見出しの警告クリック: クエリを展開してCI失敗中の先頭PRへスクロールする。
    private func jumpToFirstFailure(_ config: QueryConfig) {
        let items = state.snapshot?.queries.first { $0.id == config.id }?.items ?? []
        guard let failing = items.first(where: { $0.pullRequest?.isCIFailing == true }) else { return }
        expandQuery(config.id)
        jumpTargetID = failing.id
    }

    private func toggleChecks(_ prID: String) {
        withAnimation(Motion.standard) {
            if !expandedCheckPRIDs.insert(prID).inserted {
                expandedCheckPRIDs.remove(prID)
            }
        }
    }
}

/// クエリグループ: フィード内の1クエリ分のまとまり(クエリ見出し+アイテム行の束)。
/// 見出しの右端まで伸びる罫線がグループの始まりを示す。見出しクリックで折りたたみ
/// (見出し+罫線だけが残る)、警告クリックでCI失敗中の先頭PRへジャンプする。
/// 0件のときは見出しのみ(件数0で十分。空クエリが一等地を占有しない)
struct QueryGroup: View {
    let config: QueryConfig
    let items: [WorkItem]
    let errorMessage: String?
    /// エラーが取得元ホストの障害か(灯さない)。falseなら検索式不正(赤で示す)
    let isHostIssue: Bool
    let isCollapsed: Bool
    let expandedCheckPRIDs: Set<String>
    let onToggleCollapse: () -> Void
    let onJumpToFirstFailure: () -> Void
    let onToggleChecks: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            if let errorMessage {
                Text(errorMessage)
                    .font(.annotation)
                    .foregroundStyle(isHostIssue ? AnyShapeStyle(Color.textTertiary) : AnyShapeStyle(Color.critical))
                    .lineLimit(2)
                    .padding(.leading, Metrics.textRail)
                    .padding(.trailing, Metrics.rowPadding)
                    .padding(.bottom, 4)
            }
            if !isCollapsed {
                // 行間にDividerを挟まない(横線=グループ境界の一対一を守る)。
                // 行の区切りは余白と、行頭グリフ(secondary)・タイトル(15px)のリズムが担う
                ForEach(items) { item in
                    itemRow(item)
                        .id(item.id)
                }
            }
        }
    }

    private var header: some View {
        HStack(spacing: 6) {
            // 行グリフと同じ幅の列に載せて、開閉シェブロンとCIアイコンの中心を縦に揃える
            Image(systemName: Glyph.Chevron.closed)
                .font(.sectionChevron)
                .foregroundStyle(Color.textTertiary)
                .rotationEffect(isCollapsed ? .zero : .degrees(90))
                .frame(width: Metrics.glyphColumnWidth)
            // 行タイトル(14 medium primary)の縞の中で境界として立つようprimary
            // (secondaryではスクロール中に埋没する)。役割見出し(アクティビティ等)はsecondaryのまま
            Text(config.name)
                .font(.heading)
                .foregroundStyle(Color.textPrimary)
            // 件数はチップ状のバッジで示す(ラベルチップと同じ Capsule + chipFill の
             // 文法。バッジの服はラベルと揃え、状態は文字色でだけ表す)
            HeaderBadge(
                text: "\(items.count)",
                foreground: AnyShapeStyle(Color.textSecondary)
            )
            // CI失敗件数のインジケータ。ラベルチップと同じ chipFill の服のまま、
            // 中身の×+数字を criticalStrong で赤く見せる。総件数バッジとの対で
            // 「12 中 6 が失敗」と読める。クリックで先頭失敗PRへジャンプ
            let failCount = items.filter { $0.pullRequest?.isCIFailing == true }.count
            if failCount > 0 {
                Button(action: onJumpToFirstFailure) {
                    HeaderBadge(
                        symbol: Glyph.CISummary.failure,
                        text: "\(failCount)",
                        foreground: AnyShapeStyle(Color.criticalStrong)
                    )
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("チェック失敗中のPRへ移動")
            }
            // 見出しから右端まで伸びる罫線 — フィード内の線はこれだけ(=グループ境界)
            Rectangle()
                .fill(.separator)
                .frame(height: 1)
        }
        // 行(rowPadding)とインセットを揃える
        .padding(.horizontal, Metrics.rowPadding)
        .contentShape(Rectangle())
        // クリック=折りたたみ(内側の警告ボタンが優先される)。
        // 並び替えはサイドバーのドラッグ(SidebarReorderHandle)で行う
        .onTapGesture(perform: onToggleCollapse)
        .padding(.top, 14)
        .padding(.bottom, 4)
        .id(config.id.uuidString)
    }

    @ViewBuilder
    private func itemRow(_ item: WorkItem) -> some View {
        switch item {
        case let .pullRequest(pr):
            PullRequestRow(
                pr: pr,
                isChecksExpanded: expandedCheckPRIDs.contains(pr.id),
                onToggleChecks: { onToggleChecks(pr.id) }
            )
        case let .issue(issue):
            IssueRow(issue: issue)
        }
    }
}

/// クエリ見出しに載せる小さなカプセルバッジ(総件数・CI失敗件数)。ラベルチップと
/// 完全に同じ服(Capsule + `Color.chipFill` + `Metrics.controlPaddingH`/2 +
/// `Font.annotationStrong`)で、名前の右横に対で並ぶ。状態は文字色でだけ表す
/// (失敗は `Color.criticalStrong`、総数は `Color.textSecondary`)
private struct HeaderBadge: View {
    var symbol: String?
    let text: String
    let foreground: AnyShapeStyle

    var body: some View {
        HStack(spacing: 2) {
            if let symbol {
                Image(systemName: symbol)
            }
            Text(text)
                .monospacedDigit()
        }
        .font(.annotationStrong)
        .foregroundStyle(foreground)
        .padding(.horizontal, Metrics.controlPaddingH)
        .padding(.vertical, 2)
        .background(Color.chipFill, in: Capsule())
    }
}

import Core
import SwiftUI

/// サイドバー: 左ペイン。チャンネルを最上位とするツリーに配下のクエリ行を束ね、
/// 下部に設定へのナビ行を持つ。チャンネル行クリックで選択(フィード・アクティビティの
/// スコープ切替)、クエリ行クリックでフィードの該当クエリグループへジャンプする。
/// 手動同期とチャンネル追加は見出し右端、編集・削除は各チャンネル行のホバー⚙、
/// 並び替え(=メニューバーのセグメント順)はチャンネル行のドラッグで行う。
struct SidebarView: View {
    let state: AppState
    let isSettingsSelected: Bool
    let onToggleSettings: () -> Void
    /// 見出しの同期アイコン。全ホストを即時ポーリングする(親が担う)
    let onRefresh: () -> Void
    /// 見出しの「+」。チャンネルを作成して設定ダイアログを開く(親が担う)
    let onAddChannel: () -> Void
    /// チャンネル行の「+」。そのチャンネル所属でクエリを作成しエディタを開く(親が担う)
    let onAddQuery: (UUID) -> Void
    /// チャンネル行の「⚙」。チャンネル設定ダイアログを開く(親が担う)
    let onEditChannel: (UUID) -> Void
    let onEditQuery: (UUID) -> Void
    let onToggleVisibility: (UUID) -> Void
    /// クエリ行クリック。チャンネル切替・表示切替を伴うため親が担う
    let onJumpToQuery: (QueryConfig) -> Void

    /// 折りたたみ中のサイドバーグループ(チャンネルのuuidString)
    @State private var collapsedGroupIDs: Set<String> = Set(
        UserDefaults.standard.stringArray(forKey: AppController.DefaultsKey.collapsedSidebarChannels) ?? []
    )
    @State private var dropTargetID: String?
    /// 行ターゲットの下半分にいる(= 対象の後ろに挿入する)
    @State private var dropAfterTarget = false
    /// サイドバー行のビューポート座標フレーム(ドロップ先判定用)
    @State private var rowFrames: [String: CGRect] = [:]
    /// ドラッグ並び替え中のクエリid(uuidString)。ドラッグ中の行を薄く表示する
    @State private var draggingQueryID: String?
    /// ドラッグ並び替え中のチャンネルid(uuidString)。ドラッグ中のグループを薄く表示する
    @State private var draggingChannelID: String?
    /// チャンネルドラッグのドロップ先グループ(グループキー)
    @State private var channelDropTargetKey: String?
    /// グループターゲットの下半分にいる(= 対象グループの後ろに挿入する)
    @State private var dropAfterChannel = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // サイドバーの見出し。並んでいるのはクエリ定義そのもの。右端の「+」でチャンネルを追加する。
            // 高さはチャンネルバーと揃える(同じ14ptテキストの中央揃えでベースラインも一致する)
            HStack(spacing: 6) {
                Image(systemName: "line.3.horizontal.decrease")
                    .font(.inlineIcon)
                    .foregroundStyle(Color.textSecondary)
                    .frame(width: Metrics.glyphColumnWidth)
                Text("クエリ")
                    .font(.sidebarItem)
                    .foregroundStyle(Color.textPrimary)
                    .lineLimit(1)
                Spacer()
                FooterIconButton(symbol: "arrow.clockwise", help: "今すぐ同期", action: onRefresh)
                    .accessibilityLabel("今すぐ同期")
                FooterIconButton(symbol: "plus", help: "チャンネルを追加", action: onAddChannel)
            }
            // 件数テキストは右端揃えだが、アイコンボタンは24pt枠の中央にグリフがある。
            // 右余白を枠の半幅ぶん浅くして、+の見た目の右端を件数列に揃える。
            .padding(.leading, Metrics.headerInset)
            .padding(.trailing, Metrics.listInset)
            .frame(height: Metrics.barHeight)
            ScrollView {
                // 通常のVStack。LazyVStackは macOS 26.5 でスクロールバーのknobドラッグ中に
                // livelockを起こす(docs/freeze-diagnostics.md)。項目数は最大でも数十のためVStackで十分
                // グループはツリーとして示す: クエリ列の左に垂直レール(親アイコンの真下)。
                // 包含が線で明示されるので、カード(色面)や大きな余白には頼らない
                VStack(alignment: .leading, spacing: 8) {
                    let groups = channelGroups(state.configs)
                    ForEach(Array(groups.enumerated()), id: \.offset) { _, group in
                        channelGroup(group)
                    }
                }
                .padding(Metrics.listInset)
            }
            .coordinateSpace(name: "sidebarDrop")
            .onPreferenceChange(SidebarRowFramePreference.self) { rowFrames = $0 }
            .background {
                SidebarReorderHandle(
                    rowFrames: rowFrames,
                    onBegin: { id in
                        // チャンネル見出しを掴んだらグループごとの並び替え、
                        // クエリ行なら従来の行並び替え。未所属グループ(削除済み受け皿)は動かせない
                        if id.hasPrefix("header:") {
                            let key = String(id.dropFirst("header:".count))
                            guard key != Self.unaffiliatedGroupKey else { return }
                            draggingChannelID = key
                        } else {
                            draggingQueryID = id
                        }
                    },
                    onUpdate: { y in
                        if draggingChannelID != nil {
                            let target = channelDropTarget(atY: y)
                            channelDropTargetKey = target?.key
                            dropAfterChannel = target?.after ?? false
                        } else {
                            dropTargetID = dropTarget(atY: y)
                            if let id = dropTargetID, let frame = rowFrames[id] {
                                dropAfterTarget = y >= frame.midY
                            }
                        }
                    },
                    onEnd: { y in
                        // 薄表示の解除を先に単独の描画パスでコミットしてから移動する。
                        // 元はLazyVStackの「移動と属性更新の同一パス落ち」対策だが、
                        // VStack化後もSwiftUIの構造変更と属性変更の合流を分けておく方が安全
                        if let dragged = draggingChannelID {
                            draggingChannelID = nil
                            channelDropTargetKey = nil
                            Task { @MainActor in
                                moveChannel(draggedID: dragged, atY: y)
                            }
                            return
                        }
                        let dragged = draggingQueryID
                        draggingQueryID = nil
                        dropTargetID = nil
                        guard let dragged, let target = dropTarget(atY: y) else { return }
                        Task { @MainActor in
                            moveQuery(draggedID: dragged, target: target)
                        }
                    }
                )
            }
            // 異常時のカード。ScrollViewの外側・設定行の直上に固定して、クエリ一覧が
            // 長くても隠れないようにする(騒がず、次の行動=「設定」への導線と同じ列に置く)
            if let card = Self.statusCard(for: state.status) {
                card
                    .padding(.horizontal, Metrics.listInset)
                    .padding(.top, Metrics.listInset)
            }
            SidebarNavRow(
                title: "設定",
                symbol: "gearshape",
                isSelected: isSettingsSelected,
                action: onToggleSettings
            )
            .padding(Metrics.listInset)
        }
        #if DEBUG
        // UI検証用: 指定名のチャンネルを先頭グループの位置へドラッグしたのと同じ経路で移動する
        // (マウス合成ができない環境でドロップ判定と保存・反映を検証するため)。objectにチャンネル名を渡す
        .onReceive(
            DistributedNotificationCenter.default()
                .publisher(for: .init("com.tokibi.GHMenubar.debug.moveChannelToTop"))
                .receive(on: DispatchQueue.main)
        ) { note in
            guard let name = note.object as? String,
                  let channel = state.channels.first(where: { $0.name == name }),
                  let top = channelGroupFrames().first else { return }
            moveChannel(draggedID: channel.id.uuidString, atY: top.frame.minY - 1)
        }
        #endif
    }

    /// 異常時のカード。認証は赤(要行動)、レート制限は橙(待機)、ネットワーク断は
    /// グレー(自動復帰)。ok / settingUpは何も出さない
    private static func statusCard(for status: AppStatus) -> StatusCard? {
        switch status {
        case let .authError(message):
            return StatusCard(
                symbol: "exclamationmark.triangle.fill",
                message: message,
                tint: Color.critical
            )
        case let .rateLimited(until):
            let suffix = until.map { "(\($0.formatted(date: .omitted, time: .shortened))に再開)" } ?? ""
            return StatusCard(
                symbol: "clock",
                message: "レート制限中\(suffix)",
                tint: Color.caution
            )
        case .networkError:
            return StatusCard(
                symbol: "wifi.slash",
                message: "オフライン — 前回の取得結果を表示しています",
                tint: Color.textSecondary
            )
        case .ok, .settingUp:
            return nil
        }
    }

    // MARK: - チャンネルグループ(チャンネル行+配下のクエリ行+ツリーレール)

    private func channelGroup(
        _ group: (channel: ChannelConfig?, configs: [QueryConfig])
    ) -> some View {
        let key = Self.groupKey(group.channel)
        return VStack(alignment: .leading, spacing: 1) {
            SidebarChannelRow(
                channel: group.channel,
                isSelected: group.channel?.id == state.effectiveSelectedChannelID,
                isCollapsed: collapsedGroupIDs.contains(key),
                canAddQuery: state.configs.count < QueryConfig.maxQueries,
                onSelect: {
                    guard let channel = group.channel else { return }
                    state.setSelectedChannel(channel.id)
                },
                onToggleCollapse: { toggleGroup(key) },
                onAddQuery: {
                    guard let channel = group.channel else { return }
                    onAddQuery(channel.id)
                },
                onEditChannel: {
                    guard let channel = group.channel else { return }
                    onEditChannel(channel.id)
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
                    RoundedRectangle(cornerRadius: Radius.indicator)
                        .fill(Color.accentColor)
                        .frame(height: 2)
                }
            }
            if !collapsedGroupIDs.contains(key) {
                VStack(alignment: .leading, spacing: 1) {
                    ForEach(group.configs) { config in
                        SidebarQueryRow(
                            config: config,
                            count: queryItems(config.id).count,
                            isInSelectedChannel:
                                group.channel?.id == state.effectiveSelectedChannelID,
                            hostIssueMessage: hostIssueMessage(for: config),
                            onSelect: { onJumpToQuery(config) },
                            onEdit: { onEditQuery(config.id) },
                            onToggleVisibility: { onToggleVisibility(config.id) }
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
                                RoundedRectangle(cornerRadius: Radius.indicator)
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
                // ツリーレールは親アイコンの中心(行pad8+アイコン列14の中央=15)
                // から下ろす。子テキスト(28)との間隔は12。
                // 選択中チャンネルのレールは濃く・わずかに太くする(選択の表現。背景色は使わない)。
                // 太らせても中心x=15を保つようleadingで補正し、overlayなので文字位置は動かない
                .overlay(alignment: .leading) {
                    let isSelectedGroup =
                        group.channel?.id == state.effectiveSelectedChannelID
                    RoundedRectangle(cornerRadius: Radius.rail)
                        .fill(isSelectedGroup
                            ? AnyShapeStyle(Color.textSecondary)
                            : AnyShapeStyle(Color.textQuaternary))
                        .frame(width: isSelectedGroup ? Metrics.railWidthSelected : Metrics.railWidth)
                        .padding(.leading, isSelectedGroup ? 13.5 : 14)
                        .padding(.vertical, 3)
                }
            }
        }
        // チャンネルドラッグ中はグループごと薄くし、挿入線はグループの上辺/下辺に出す
        // (クエリドラッグの行単位の表現と同じ文法をグループ単位に広げたもの)
        .opacity(draggingChannelID == key ? 0.5 : 1)
        .overlay {
            if let edge = channelDropIndicatorEdge(forKey: key) {
                RoundedRectangle(cornerRadius: Radius.indicator)
                    .fill(Color.accentColor)
                    .frame(height: 2)
                    .frame(
                        maxHeight: .infinity,
                        alignment: edge == .bottom ? .bottom : .top
                    )
            }
        }
    }

    /// グループ開閉のトグル。状態は再起動後も維持する
    private func toggleGroup(_ key: String) {
        withAnimation(Motion.standard) {
            if !collapsedGroupIDs.insert(key).inserted {
                collapsedGroupIDs.remove(key)
            }
        }
        UserDefaults.standard.set(
            Array(collapsedGroupIDs),
            forKey: AppController.DefaultsKey.collapsedSidebarChannels
        )
    }

    /// クエリの取得元ホストに障害があれば、その注記メッセージを返す(行のアイコン表示用)
    private func hostIssueMessage(for config: QueryConfig) -> String? {
        state.snapshot?.hostIssues
            .first { $0.hostID == (config.hostID ?? GitHubHost.dotCom.id) }?
            .message
    }

    private func queryItems(_ id: UUID) -> [WorkItem] {
        state.snapshot?.queries.first { $0.id == id }?.items ?? []
    }

    // MARK: - チャンネルグルーピング(所属チャンネルごとにクエリをまとめる)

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

    // MARK: - ドラッグ並び替え

    /// ドラッグ中のY座標(sidebarDrop空間)からドロップ先の行を返す。
    /// 行間の余白や上下のはみ出しは最寄りの行に丸める(端までドラッグしても反応が途切れない)
    private func dropTarget(atY y: CGFloat) -> String? {
        let ordered = rowFrames.sorted { $0.value.minY < $1.value.minY }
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
    /// 保存順は表示(チャンネルグループ)の平坦化順に揃え、フィードも同じ順になる。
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

    // MARK: - チャンネルのドラッグ並び替え(グループ単位。並び順=メニューバーのセグメント順)

    /// チャンネルグループ(見出し+展開中の配下クエリ行)のビューポート座標フレーム。表示順に返す。
    /// 折りたたみ中のグループは見出し行のフレームだけになる
    private func channelGroupFrames() -> [(key: String, frame: CGRect)] {
        channelGroups(state.configs).compactMap { group in
            let key = Self.groupKey(group.channel)
            guard var frame = rowFrames["header:\(key)"] else { return nil }
            for config in group.configs {
                if let rowFrame = rowFrames[config.id.uuidString] {
                    frame = frame.union(rowFrame)
                }
            }
            return (key, frame)
        }
    }

    /// ドラッグ中のY座標からドロップ先のグループと前後(上半分=前、下半分=後ろ)を返す。
    /// グループ間の余白や上下のはみ出しは最寄りのグループに丸める(クエリドラッグと同じ流儀)
    private func channelDropTarget(atY y: CGFloat) -> (key: String, after: Bool)? {
        let frames = channelGroupFrames()
        guard let first = frames.first, let last = frames.last else { return nil }
        if y < first.frame.minY { return (first.key, false) }
        if y >= last.frame.maxY { return (last.key, true) }
        guard let hit = frames.first(where: { y >= $0.frame.minY && y < $0.frame.maxY })
            ?? frames.min(by: { abs($0.frame.midY - y) < abs($1.frame.midY - y) })
        else { return nil }
        return (hit.key, y >= hit.frame.midY)
    }

    /// 挿入線を出す辺(グループの上辺=前、下辺=後ろ)。ドラッグ中のグループ自身には出さない
    private func channelDropIndicatorEdge(forKey key: String) -> Edge? {
        guard channelDropTargetKey == key,
              let dragging = draggingChannelID,
              dragging != key else { return nil }
        return dropAfterChannel ? .bottom : .top
    }

    /// ドロップ先グループの前後へチャンネルを挿入する。未所属グループ(常に末尾表示)への
    /// ドロップは実チャンネルの末尾に入れる。保存先は設定ダイアログと同じstoreなので双方向に
    /// 同期し、メニューバーのセグメント順にも即反映される
    private func moveChannel(draggedID: String, atY y: CGFloat) {
        guard let target = channelDropTarget(atY: y), target.key != draggedID else { return }
        var channels = ChannelConfigStore().load()
        guard let fromIndex = channels.firstIndex(where: { $0.id.uuidString == draggedID }) else { return }
        let moved = channels.remove(at: fromIndex)
        let insertionIndex: Int
        if let targetIndex = channels.firstIndex(where: { $0.id.uuidString == target.key }) {
            insertionIndex = target.after ? targetIndex + 1 : targetIndex
        } else {
            insertionIndex = channels.count
        }
        channels.insert(moved, at: insertionIndex)
        ChannelConfigStore().save(channels)
        // store側の正規化(デフォルトチャンネルの補完など)込みで読み直して反映する
        state.channels = ChannelConfigStore().load()
    }
}

/// サイドバー行のフレーム収集(ドロップ先判定用)。
private struct SidebarRowFramePreference: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue()) { _, new in new }
    }
}

/// チャンネル行: サイドバー最上位の行。クリックで選択し、フィード・アクティビティの
/// 表示スコープをそのチャンネルに切り替える。ホバーで右端に「⚙」(チャンネル設定)、
/// 「+」(クエリ追加)、シェブロン(配下クエリの開閉)。折りたたみ中はシェブロンを
/// 非ホバーでも薄く残す(クエリ0件のチャンネルと見分けるため。クエリ行の眼アイコンと同じ流儀)。
/// nilチャンネルは削除済みチャンネルを参照するクエリの受け皿(選択・追加・設定は不可)。
struct SidebarChannelRow: View {
    let channel: ChannelConfig?
    let isSelected: Bool
    let isCollapsed: Bool
    let canAddQuery: Bool
    let onSelect: () -> Void
    let onToggleCollapse: () -> Void
    let onAddQuery: () -> Void
    let onEditChannel: () -> Void

    @State private var isHovering = false

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: channel?.symbolName ?? "questionmark.circle.dashed")
                .font(.inlineIcon)
                .foregroundStyle(isSelected ? AnyShapeStyle(Color.textPrimary) : AnyShapeStyle(Color.textSecondary))
                .frame(width: 14)
            // 選択は背景ではなくウェイトと明度で示す(レールの濃さと合わせて「今ここ」を作る)。
            // 明暗の主役はグループ全体(配下クエリも一緒に沈む)なので、見出し単体はsecondaryで足りる
            Text(channel?.name ?? "不明なチャンネル")
                .font(.system(size: TypeScale.support, weight: isSelected ? .semibold : .medium))
                .foregroundStyle(isSelected ? AnyShapeStyle(Color.textPrimary) : AnyShapeStyle(Color.textSecondary))
                .lineLimit(1)
            Spacer(minLength: 4)
            if isHovering, channel != nil {
                // クエリ行の⚙(クエリ設定)と同じ位置取り: ホバー操作列の左端
                Button(action: onEditChannel) {
                    Image(systemName: "gearshape")
                        .font(.inlineIcon)
                        .foregroundStyle(Color.textSecondary)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("チャンネル設定")
            }
            if isHovering, canAddQuery, channel != nil {
                // 行のテキスト(13pt、行高約16pt)より背の高い要素を出すと、ホバーの
                // たびに行が縦に伸びて下の行がガタつく。クエリ行の⚙/👁と同じく
                // グリフのみ(フレームなし)で行高に収める
                Button(action: onAddQuery) {
                    Image(systemName: "plus")
                        .font(.controlIcon)
                        .foregroundStyle(Color.textSecondary)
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
                        .font(.channelChevron)
                        .foregroundStyle(isHovering ? AnyShapeStyle(Color.textSecondary) : AnyShapeStyle(Color.textTertiary))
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
            isHovering ? Color.rowHoverFill : Color.clear,
            in: RoundedRectangle(cornerRadius: Radius.row)
        )
        .onHover { isHovering = $0 }
    }
}

/// クエリ行: チャンネル配下の行。クリックでフィードの該当クエリグループへジャンプ、
/// ホバーで編集(⚙)と表示切り替え(👁)を出す。
/// 並び替えドラッグは行自身では扱わない(SidebarReorderHandleが担う)。
struct SidebarQueryRow: View {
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
        if !config.isVisible { return AnyShapeStyle(Color.textTertiary) }
        return isInSelectedChannel ? AnyShapeStyle(Color.textPrimary) : AnyShapeStyle(Color.textSecondary)
    }

    var body: some View {
        HStack(spacing: 6) {
            Text(config.name)
                .font(.sidebarItem)
                .foregroundStyle(titleStyle)
                .lineLimit(1)
                // サイドバー幅で切れる長い名前はツールチップで全文を示す
                .help(config.name)
            if let hostIssueMessage {
                // 障害は行動できない継続状態なので灯さない(色=要行動)。詳細はホバーで示す
                Image(systemName: "exclamationmark.triangle")
                    .font(.system(size: 10))
                    .foregroundStyle(Color.textTertiary)
                    .help(hostIssueMessage)
            }
            Spacer(minLength: 4)
            if isHovering {
                Button(action: onEdit) {
                    Image(systemName: "gearshape")
                        .font(.inlineIcon)
                        .foregroundStyle(Color.textSecondary)
                }
                .buttonStyle(.plain)
                .help("クエリ設定")
                Button(action: onToggleVisibility) {
                    Image(systemName: config.isVisible ? "eye" : "eye.slash")
                        .font(.inlineIcon)
                        .foregroundStyle(Color.textSecondary)
                }
                .buttonStyle(.plain)
                .help(config.isVisible ? "一覧から隠す" : "一覧に表示する")
            } else if !config.isVisible {
                Image(systemName: "eye.slash")
                    .font(.inlineIcon)
                    .foregroundStyle(Color.textTertiary)
            } else if count > 0 {
                Text("\(count)")
                    .font(.annotationStrong)
                    .monospacedDigit()
                    .foregroundStyle(Color.textTertiary)
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .contentShape(Rectangle())
        // クリック=ジャンプ(内側の⚙/👁ボタンが優先される)
        .onTapGesture(perform: onSelect)
        .background(
            isHovering ? Color.rowHoverFill : Color.clear,
            in: RoundedRectangle(cornerRadius: Radius.row)
        )
        .onHover { isHovering = $0 }
    }
}

/// 状況カード。サイドバー下部・「設定」の真上・ScrollViewの外側に置く。
/// クエリ一覧が長くてもスクロールで隠れず、次に起きること(またはユーザーが取る行動)を
/// 短く掲げる。面は`tint`の薄い塗り(0.10)で、行頭CIグリフの柔らかい面と同じ言語。
/// 内部にリンクや操作は持たない — 実行や復帰はターミナル/時間経過に任せ、ここは通知に徹する
struct StatusCard: View {
    let symbol: String
    let message: String
    let tint: Color

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Image(systemName: symbol)
                .font(.inlineIcon)
                .foregroundStyle(tint)
                // タイトル行(annotation 12pt)の光学中心に合わせる。円グリフではないので
                // 上端揃えのままだと文字より半歩下がって見える
                .padding(.top, 1)
            Text(message)
                .font(.annotation)
                .foregroundStyle(Color.textPrimary)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(10)
        .background(
            tint.opacity(0.10),
            in: RoundedRectangle(cornerRadius: Radius.card)
        )
    }
}

/// ナビ行: サイドバー下部の設定への入口。選択中は背景が付く。
struct SidebarNavRow: View {
    let title: String
    let symbol: String
    let isSelected: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: symbol)
                    .font(.inlineIcon)
                    .foregroundStyle(Color.textSecondary)
                    .frame(width: Metrics.glyphColumnWidth)
                Text(title)
                    .font(.sidebarItem)
                    .foregroundStyle(Color.textPrimary)
                Spacer()
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
            .contentShape(RoundedRectangle(cornerRadius: Radius.row))
        }
        .buttonStyle(.plain)
        .background(
            isSelected
                ? Color.navSelectedFill
                : (isHovering ? Color.rowHoverFill : Color.clear),
            in: RoundedRectangle(cornerRadius: Radius.row)
        )
        .onHover { isHovering = $0 }
    }
}

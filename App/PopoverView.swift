import SwiftUI
import Core

/// デザイン方針: 「色は行動が必要なものにだけ灯る」
/// - 彩色は 失敗CI(赤) / 要修正(橙) / 未読ドット(青) のみ。成功・保留は灰色に沈める
/// - 行はタイトル(13/medium/primary) + メタ行(11/secondary)の2段。階層はウェイトと不透明度で作る
/// - 列ヘッダはスクロール外の固定ゾーン。件数と警告をここに集約する
struct PopoverView: View {
    let state: AppState

    @Environment(\.openSettings) private var openSettings

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            topBar
            Divider()
            HStack(alignment: .top, spacing: 0) {
                workColumn
                Divider()
                notificationColumn
            }
            // MenuBarExtra(.window)ではScrollViewの理想高さが0になるため固定高さが必要
            .frame(height: 560)
            Divider()
            footer
        }
        .frame(width: 920)
        // MenuBarExtraのデフォルトは壁紙が透けるマテリアル。不透明にして読みやすさを優先する
        .background(Color(nsColor: .windowBackgroundColor))
    }

    // MARK: - Columns

    /// 左列: ユーザー定義セクションを設定順に縦積み。
    /// 先頭セクションが主役として残り領域を取り、以降は件数に応じた高さに抑える。
    private var workColumn: some View {
        VStack(spacing: 0) {
            if state.configs.isEmpty {
                Text("セクションがありません(設定から追加できます)")
                    .font(.system(size: 12))
                    .foregroundStyle(.tertiary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ForEach(Array(state.configs.enumerated()), id: \.element.id) { index, config in
                    if index > 0 {
                        Divider()
                    }
                    sectionZone(config, flexible: index == 0)
                }
            }
        }
        .frame(maxWidth: .infinity)
    }

    @ViewBuilder
    private func sectionZone(_ config: SectionConfig, flexible: Bool) -> some View {
        let sectionSnapshot = state.snapshot?.sections.first { $0.id == config.id }
        let items = sectionSnapshot?.items ?? []
        let zone = zone(
            title: config.name,
            symbolName: config.symbolName,
            count: items.count,
            showWarning: items.contains { $0.pullRequest?.isCIFailing == true },
            errorMessage: sectionSnapshot?.errorMessage
        ) {
            rows(of: items) { item in
                itemRow(item)
            }
        }
        if flexible {
            zone
        } else {
            zone.frame(height: adaptiveZoneHeight(count: items.count, maxRows: 4))
        }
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
                    }
                }
            }
        }
    }

    /// 件数に応じたゾーン高さ(ヘッダ + 最大maxRows行分)。空でも「なし」1行分は確保する。
    private func adaptiveZoneHeight(count: Int, maxRows: Int) -> CGFloat {
        let visibleRows = CGFloat(min(max(count, 1), maxRows))
        return 42 + visibleRows * 52
    }

    private var notificationColumn: some View {
        zone(title: "通知", symbolName: "bell", count: state.snapshot?.notifications.count) {
            rows(of: state.snapshot?.notifications ?? []) { item in
                ItemRow(url: item.webURL) {
                    HStack(alignment: .top, spacing: 10) {
                        glyph(Self.reasonSymbol(item.reason), style: AnyShapeStyle(.secondary))
                        VStack(alignment: .leading, spacing: 3) {
                            titleText(item.title)
                            metaLine([
                                meta(item.repository),
                                meta(Self.localizedReason(item.reason)),
                                relativeTime(item.updatedAt),
                            ])
                        }
                    }
                }
            }
        }
        .frame(width: 340)
    }

    // MARK: - Zone(固定ヘッダ + スクロール領域)

    private func zone(
        title: String,
        symbolName: String? = nil,
        count: Int?,
        showWarning: Bool = false,
        errorMessage: String? = nil,
        @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    if let symbolName {
                        Image(systemName: symbolName)
                            .font(.system(size: 10))
                            .foregroundStyle(.secondary)
                    }
                    Text(title)
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(.secondary)
                    if let count {
                        Text("\(count)")
                            .font(.system(size: 11, weight: .medium))
                            .monospacedDigit()
                            .foregroundStyle(.tertiary)
                    }
                    if showWarning {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .font(.system(size: 10))
                            .foregroundStyle(.red)
                    }
                    Spacer()
                }
                if let errorMessage {
                    Text("クエリエラー: \(errorMessage)")
                        .font(.system(size: 11))
                        .foregroundStyle(.red)
                        .lineLimit(2)
                }
            }
            .padding(.horizontal, 18)
            .padding(.top, 14)
            .padding(.bottom, 8)

            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    content()
                }
                .padding(.horizontal, 8)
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
                .font(.system(size: 12))
                .foregroundStyle(.tertiary)
                .padding(.horizontal, 10)
                .padding(.top, 8)
        } else {
            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                if index > 0 {
                    // 行の区切りは余白ではなくインセット付きDividerで示す(テキストの先頭に揃える)
                    Divider()
                        .padding(.leading, 34)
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
                }
            }
        }
    }

    private func prMeta(_ pr: PullRequest) -> [Text] {
        var parts: [Text] = [meta("\(pr.repository)#\(pr.number)")]
        if pr.isDraft {
            parts.append(meta("Draft"))
        }
        switch pr.reviewDecision {
        case .changesRequested:
            parts.append(
                Text("要修正")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.orange)
            )
        case .approved:
            parts.append(meta("承認済み"))
        case .reviewRequired, .none:
            break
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
            Color.clear.frame(width: 14, height: 14)
        }
    }

    private func glyph(_ systemName: String, style: AnyShapeStyle) -> some View {
        Image(systemName: systemName)
            .font(.system(size: 12))
            .foregroundStyle(style)
            .frame(width: 14)
            .padding(.top, 1)
    }

    // MARK: - Text building blocks

    private func titleText(_ title: String, dimmed: Bool = false) -> some View {
        Text(title)
            .font(.system(size: 13, weight: .medium))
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
            .font(.system(size: 11))
            .foregroundStyle(.secondary)
    }

    private func relativeTime(_ date: Date) -> Text {
        Text(date, format: .relative(presentation: .named))
            .font(.system(size: 11))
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

    // MARK: - Top bar / Footer

    @ViewBuilder
    private var topBar: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                if let lastUpdated = state.lastUpdated {
                    Text("最終更新: \(lastUpdated, format: .relative(presentation: .named))")
                        .font(.system(size: 11))
                        .foregroundStyle(.secondary)
                } else {
                    Text("取得中...")
                        .font(.system(size: 11))
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if case .networkError = state.status {
                    Image(systemName: "wifi.slash")
                        .font(.system(size: 11))
                        .foregroundStyle(.secondary)
                }
            }
            statusWarning
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 10)
    }

    @ViewBuilder
    private var statusWarning: some View {
        switch state.status {
        case let .authError(message):
            Text(message)
                .font(.system(size: 11))
                .foregroundStyle(.red)
        case let .rateLimited(until):
            if let until {
                Text("レート制限中(\(until, format: .dateTime.hour().minute())に再開)")
                    .font(.system(size: 11))
                    .foregroundStyle(.orange)
            } else {
                Text("レート制限中")
                    .font(.system(size: 11))
                    .foregroundStyle(.orange)
            }
        default:
            EmptyView()
        }
    }

    private var footer: some View {
        HStack {
            Button("設定...") {
                openSettings()
                // LSUIElementアプリは非アクティブのままだと設定ウィンドウが背面に開くため明示的に前面化する
                NSApp.activate(ignoringOtherApps: true)
            }
            Spacer()
            Button("終了") {
                NSApplication.shared.terminate(nil)
            }
        }
        .controlSize(.small)
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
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
                .padding(.vertical, 9)
                .contentShape(RoundedRectangle(cornerRadius: 7))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.primary.opacity(0.06) : Color.clear,
            in: RoundedRectangle(cornerRadius: 7)
        )
        .onHover { isHovering = $0 }
    }
}

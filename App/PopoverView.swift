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
                prColumn
                Divider()
                issueColumn
                Divider()
                notificationColumn
            }
            // MenuBarExtra(.window)ではScrollViewの理想高さが0になるため固定高さが必要
            .frame(height: 440)
            Divider()
            footer
        }
        .frame(width: 760)
        // MenuBarExtraのデフォルトは壁紙が透けるマテリアル。不透明にして読みやすさを優先する
        .background(Color(nsColor: .windowBackgroundColor))
    }

    // MARK: - Columns

    private var prColumn: some View {
        VStack(spacing: 0) {
            zone(title: "レビュー依頼", count: state.snapshot?.reviewRequested.count) {
                rows(of: state.snapshot?.reviewRequested ?? []) { pr in
                    prRow(pr, showReviewState: false)
                }
            }
            Divider()
            zone(
                title: "自分のPR",
                count: state.snapshot?.myPRs.count,
                showWarning: state.hasCIFailure
            ) {
                rows(of: state.snapshot?.myPRs ?? []) { pr in
                    prRow(pr, showReviewState: true)
                }
            }
            .frame(height: myPRZoneHeight)
        }
        .frame(maxWidth: .infinity)
    }

    /// 自分のPRは通常少数なので、件数に応じた高さ(最大3行分)に抑えてレビュー依頼に領域を譲る
    private var myPRZoneHeight: CGFloat {
        let count = state.snapshot?.myPRs.count ?? 0
        let visibleRows = CGFloat(min(max(count, 1), 3))
        return 34 + visibleRows * 50
    }

    private var issueColumn: some View {
        zone(title: "アサインissue", count: state.snapshot?.assignedIssues.count) {
            rows(of: state.snapshot?.assignedIssues ?? []) { issue in
                ItemRow(url: issue.url) {
                    HStack(alignment: .top, spacing: 8) {
                        glyph("smallcircle.filled.circle", style: AnyShapeStyle(.tertiary))
                        VStack(alignment: .leading, spacing: 2) {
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
        .frame(maxWidth: .infinity)
    }

    private var notificationColumn: some View {
        zone(title: "通知", count: state.snapshot?.notifications.count) {
            rows(of: state.snapshot?.notifications ?? []) { item in
                ItemRow(url: item.webURL) {
                    HStack(alignment: .top, spacing: 8) {
                        Circle()
                            .fill(.blue)
                            .frame(width: 7, height: 7)
                            .padding(.horizontal, 3.5)
                            .padding(.top, 5)
                        VStack(alignment: .leading, spacing: 2) {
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
        .frame(maxWidth: .infinity)
    }

    // MARK: - Zone(固定ヘッダ + スクロール領域)

    private func zone(
        title: String,
        count: Int?,
        showWarning: Bool = false,
        @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 6) {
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
            .padding(.horizontal, 14)
            .padding(.top, 10)
            .padding(.bottom, 6)

            ScrollView {
                LazyVStack(alignment: .leading, spacing: 1) {
                    content()
                }
                .padding(.horizontal, 6)
                .padding(.bottom, 8)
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
                .padding(.horizontal, 8)
                .padding(.top, 6)
        } else {
            ForEach(items) { item in
                row(item)
            }
        }
    }

    // MARK: - Rows

    private func prRow(_ pr: PullRequest, showReviewState: Bool) -> some View {
        ItemRow(url: pr.url) {
            HStack(alignment: .top, spacing: 8) {
                ciGlyph(pr.ciState)
                VStack(alignment: .leading, spacing: 2) {
                    titleText(pr.title, dimmed: pr.isDraft)
                    metaLine(prMeta(pr, showReviewState: showReviewState))
                }
            }
        }
    }

    private func prMeta(_ pr: PullRequest, showReviewState: Bool) -> [Text] {
        var parts: [Text] = [meta("\(pr.repository)#\(pr.number)")]
        if pr.isDraft {
            parts.append(meta("Draft"))
        }
        if showReviewState {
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
            .font(.system(size: 11))
            .foregroundStyle(.secondary)
    }

    private func relativeTime(_ date: Date) -> Text {
        Text(date, format: .relative(presentation: .named))
            .font(.system(size: 11))
            .foregroundStyle(.tertiary)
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
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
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
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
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
                .padding(.horizontal, 8)
                .padding(.vertical, 6)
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

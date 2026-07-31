import Core
import SwiftUI

/// アクティビティ(右ペイン): 検知イベントの履歴。開閉はチャンネルバーのボタンから。
/// イベントはクエリ紐付けなので、クエリのチャンネル移動に過去の行も追従する
struct ActivityView: View {
    let controller: AppController

    @State private var confirmingClear = false

    private var state: AppState { controller.state }

    var body: some View {
        let entries = state.timelineEntries(inChannel: state.effectiveSelectedChannelID)
        VStack(spacing: 0) {
            header(entryCount: entries.count)
            list(entries)
        }
    }

    /// 固定ヘッダ(スクロール外)。右端に全消去の入口を置く
    private func header(entryCount: Int) -> some View {
        HStack(spacing: 6) {
            Text("アクティビティ")
                .font(.heading)
                .foregroundStyle(Color.textSecondary)
            Spacer()
            clearAccessory(count: entryCount)
        }
        .padding(.horizontal, Metrics.headerInset)
        .padding(.top, 14)
        .padding(.bottom, 8)
    }

    /// アクティビティの一覧。選択中チャンネルにスコープされ、
    /// 複数クエリが同時に拾った同一イベントは1行に畳まれている
    private func list(_ entries: [TimelineEntry]) -> some View {
        ScrollView {
            // 通常のVStack。理由はサイドバー・フィードと同じ(SwiftUIのlivelock回避。
            // docs/freeze-diagnostics.md)。タイムラインは上限200件(TimelineStore.maxEvents)
            // なのでVStackで十分
            VStack(alignment: .leading, spacing: 0) {
                DividedRows(items: entries, emptyText: "なし") { entry in
                    ActivityRow(entry: entry)
                }
            }
            .padding(.horizontal, Metrics.listInset)
            .padding(.bottom, 12)
        }
    }

    /// 履歴の消去は取り消せない操作なので、2段階クリックで確定する。
    /// 消えるのは選択中チャンネルの分だけ(他チャンネルの履歴は残る)。
    /// 確認状態は4秒で自動キャンセル。
    @ViewBuilder
    private func clearAccessory(count: Int) -> some View {
        if count > 0 {
            if confirmingClear {
                Button {
                    confirmingClear = false
                    controller.clearTimeline(inChannel: state.effectiveSelectedChannelID)
                } label: {
                    Text("履歴を消去する")
                        .font(.annotationStrong)
                        .foregroundStyle(Color.textSecondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, Metrics.controlPaddingV)
                        .background(Color.capsuleFill, in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .help("もう一度クリックで確定")
                .task {
                    try? await Task.sleep(for: .seconds(4))
                    confirmingClear = false
                }
            } else {
                RowIconButton(symbol: "trash", help: "このチャンネルの履歴を消去") {
                    confirmingClear = true
                }
            }
        }
    }
}

/// アクティビティ行: イベント1件。クリックで該当PR/issueをブラウザで開く。
/// クエリ名は現在名で表示し、複数クエリが同時に拾ったイベントは併記になる。
/// コメントイベントは取得済みの抜粋を1行で添える。
struct ActivityRow: View {
    let entry: TimelineEntry

    var body: some View {
        let event = entry.event
        var metaParts = [metaText(event.number.map { "\(event.repository)#\($0)" } ?? event.repository)]
        for queryName in entry.queryNames {
            metaParts.append(metaText(queryName))
        }
        metaParts.append(relativeTimeText(event.occurredAt))
        return HoverRow(url: event.url) { _ in
            HStack(alignment: .top, spacing: Metrics.glyphTextGap) {
                glyph(event)
                VStack(alignment: .leading, spacing: 3) {
                    Text(Self.kindLabel(event))
                        .font(.annotationStrong)
                        .foregroundStyle(Color.textSecondary)
                    titleText(event.title)
                    if let excerpt = event.commentExcerpt, !excerpt.isEmpty {
                        Text("\(event.commentAuthor.map { "\($0): " } ?? "")\(excerpt)")
                            .font(.annotation)
                            .foregroundStyle(Color.textTertiary)
                            .lineLimit(1)
                    }
                    metaLine(metaParts)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// 彩色は既存方針(色=要行動)に従う: CI失敗=赤、要修正=橙、承認=緑、他は灰。
    /// 通知由来はreasonごとのアイコンを灰で出す(履歴表示専用のレガシー)
    @ViewBuilder
    private func glyph(_ event: TimelineEvent) -> some View {
        switch event.kind {
        case .newMatch:
            rowGlyph("plus.circle", style: AnyShapeStyle(Color.textTertiary))
        case .ciFailed:
            rowGlyph("xmark.circle.fill", style: AnyShapeStyle(Color.critical))
        case .ciRecovered:
            rowGlyph("checkmark.circle", style: AnyShapeStyle(Color.textTertiary))
        case .reviewApproved:
            rowGlyph("checkmark.seal", style: AnyShapeStyle(Color.positive))
        case .changesRequested:
            rowGlyph("exclamationmark.bubble", style: AnyShapeStyle(Color.caution))
        case .newComment:
            rowGlyph("bubble.left", style: AnyShapeStyle(Color.textTertiary))
        case .notification:
            rowGlyph(Self.reasonSymbol(event.reason ?? ""), style: AnyShapeStyle(Color.textTertiary))
        }
    }

    /// イベント種別の日本語ラベル。macOS通知(Notifier)の文言と揃える
    /// (「承認されました」は行ラベルには長いので短縮)。
    /// 通知由来(レガシー)は主要reasonに専用ラベル、その他は「通知」
    static func kindLabel(_ event: TimelineEvent) -> String {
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

    /// 旧・通知由来の行のreasonアイコン(色ではなく形で種類を伝える。履歴表示専用のレガシー)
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
}

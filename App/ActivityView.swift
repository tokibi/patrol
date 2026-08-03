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
    /// 複数クエリが同時に拾った同一イベントは1行に畳まれている。
    /// 発生日でグルーピング(今日/昨日/曜日/月日)して境界を掲げる(フィードのクエリ見出し
    /// と同じ罫線+`Font.heading`の文法。折りたたみは持たない — 履歴は流し読み前提で、
    /// 隠す価値のある単位でもない)
    private func list(_ entries: [TimelineEntry]) -> some View {
        ScrollView {
            // 通常のVStack。理由はサイドバー・フィードと同じ(SwiftUIのlivelock回避。
            // docs/freeze-diagnostics.md)。タイムラインは上限200件(TimelineStore.maxEvents)
            // なのでVStackで十分。
            // 行間にDividerを挟まない(フィードと同じ文法。行の区切りは行頭グリフ・
            // 種別ラベル・タイトル15pxのリズムが担う)
            VStack(alignment: .leading, spacing: 0) {
                if entries.isEmpty {
                    Text("なし")
                        .font(.supportText)
                        .foregroundStyle(Color.textTertiary)
                        .padding(.leading, Metrics.textRail)
                        .padding(.top, 8)
                } else {
                    ForEach(groupedByDay(entries)) { group in
                        dayHeader(group.label)
                        ForEach(group.entries) { entry in
                            ActivityRow(entry: entry)
                        }
                    }
                }
            }
            .padding(.horizontal, Metrics.listInset)
            .padding(.bottom, 12)
        }
    }

    /// 日付グループの見出し。フィードのクエリ見出しと同じ罫線+`Font.heading`の文法
    /// (シェブロン列は無し=折りたたみを持たない)。左端は列端揃え(rowPadding)
    private func dayHeader(_ label: String) -> some View {
        HStack(spacing: 6) {
            Text(label)
                .font(.heading)
                .foregroundStyle(Color.textPrimary)
            Rectangle()
                .fill(.separator)
                .frame(height: 1)
        }
        .padding(.horizontal, Metrics.rowPadding)
        .padding(.top, 14)
        .padding(.bottom, 4)
    }

    /// 発生日で連続する範囲をまとめる(entriesはoccurredAt降順の前提)。
    /// バケット: 今日 / 昨日 / 直近6日は曜日 / それ以前はM月D日(年をまたぐと年も出す)
    private func groupedByDay(_ entries: [TimelineEntry]) -> [DayGroup] {
        let calendar = Calendar(identifier: .gregorian)
        let now = Date()
        var groups: [DayGroup] = []
        for entry in entries {
            let label = dayBucket(entry.event.occurredAt, now: now, calendar: calendar)
            if var last = groups.last, last.label == label {
                last.entries.append(entry)
                groups[groups.count - 1] = last
            } else {
                groups.append(DayGroup(label: label, entries: [entry]))
            }
        }
        return groups
    }

    private func dayBucket(_ date: Date, now: Date, calendar: Calendar) -> String {
        if calendar.isDateInToday(date) { return "今日" }
        if calendar.isDateInYesterday(date) { return "昨日" }
        let daysAgo = calendar.dateComponents(
            [.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)
        ).day ?? 0
        let ja = Locale(identifier: "ja_JP")
        if daysAgo < 7 {
            return date.formatted(.dateTime.locale(ja).weekday(.wide))
        }
        let sameYear = calendar.component(.year, from: date) == calendar.component(.year, from: now)
        return sameYear
            ? date.formatted(.dateTime.locale(ja).month().day())
            : date.formatted(.dateTime.locale(ja).year().month().day())
    }

    private struct DayGroup: Identifiable {
        let label: String
        var entries: [TimelineEntry]
        var id: String { label }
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
        let repoLabel = event.number.map { "\(event.repository)#\($0)" } ?? event.repository
        return HoverRow { hovering in
            HStack(alignment: .top, spacing: Metrics.glyphTextGap) {
                glyph(event)
                VStack(alignment: .leading, spacing: 3) {
                    // 1行目: 種別ラベル + `·` + クエリ名(左)+ 発生時刻(右)。
                    // 種別とクエリを一組にまとめることで、その行が「どのイベントか」を
                    // 一目で示す(2026-08-03: クエリ名をメタ行から1行目へ)
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        kindAndQueryText(event)
                            .lineLimit(1)
                            .truncationMode(.tail)
                        Spacer(minLength: 6)
                        relativeTimeText(event.occurredAt)
                    }
                    titleText(event.title)
                    if let excerpt = event.commentExcerpt, !excerpt.isEmpty {
                        Text("\(event.commentAuthor.map { "\($0): " } ?? "")\(excerpt)")
                            .font(.annotation)
                            .foregroundStyle(Color.textTertiary)
                            .lineLimit(1)
                    }
                    metaLine(
                        RepoLink(text: repoLabel, url: event.url, rowHovered: hovering),
                        rest: []
                    )
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// 「種別 · クエリ名 · クエリ名」を1つのTextとして組み立てる。区切りは`·`(quaternary)
    private func kindAndQueryText(_ event: TimelineEvent) -> Text {
        var result = Text(Self.kindLabel(event))
            .font(.annotationStrong)
            .foregroundStyle(Color.textSecondary)
        let sep = Text(" · ").foregroundStyle(Color.textQuaternary)
        for name in entry.queryNames {
            result = result + sep + metaText(name)
        }
        return result
    }

    /// 彩色は既存方針(色=要行動)に従う: CI失敗=赤、要修正=橙、承認=緑、他は灰(textSecondary)。
    /// グレー階層はPR/issue行のグリフと揃える(2026-07-31: 行間Divider廃止に合わせ、
    /// 行のリズムをグリフが担うためtextTertiaryから半歩立てた)。通知由来はreasonごとのアイコン
    @ViewBuilder
    private func glyph(_ event: TimelineEvent) -> some View {
        switch event.kind {
        case .newMatch:
            rowGlyph("plus.circle", style: AnyShapeStyle(Color.textSecondary))
        case .ciFailed:
            rowGlyph("xmark.circle.fill", style: AnyShapeStyle(Color.critical))
        case .ciRecovered:
            rowGlyph("checkmark.circle", style: AnyShapeStyle(Color.textSecondary))
        case .reviewApproved:
            rowGlyph("checkmark.seal", style: AnyShapeStyle(Color.positive))
        case .changesRequested:
            rowGlyph("exclamationmark.bubble", style: AnyShapeStyle(Color.caution))
        case .newComment:
            rowGlyph("bubble.left", style: AnyShapeStyle(Color.textSecondary))
        case .notification:
            rowGlyph(Self.reasonSymbol(event.reason ?? ""), style: AnyShapeStyle(Color.textSecondary))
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

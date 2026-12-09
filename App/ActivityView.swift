import Core
import SwiftUI

/// アクティビティ(右ペイン): 検知イベントの履歴。開閉はチャンネルバーのボタンから。
/// イベントはクエリに関連付けられているため、クエリのチャンネル移動に過去の行も追従する
struct ActivityView: View {
    /// タイトル、2タブ、操作2個を8pt間隔で無理なく並べられるヘッダ内幅。
    private static let titledHeaderMinWidth: CGFloat = 290

    let controller: AppController
    /// Activity列の固定ヘッダに載せる開閉トグルのハンドラ。ChannelNameHeaderと役割を
    /// 分担しており、activityVisible時のみこちら側に表示される(非表示時はFeed側の右端に表示される)
    let onToggleActivity: () -> Void

    @State private var selectedTab: ActivityTab = .unread
    @State private var isHovering = false

    private var state: AppState { controller.state }

    var body: some View {
        let channelID = state.effectiveSelectedChannelID
        let unreadEntries = state.timelineEntries(inChannel: channelID, archived: false)
        let archivedEntries = state.timelineEntries(inChannel: channelID, archived: true)
        let entries = selectedTab == .unread ? unreadEntries : archivedEntries
        VStack(spacing: 0) {
            header(unreadCount: unreadEntries.count, archivedCount: archivedEntries.count)
            list(entries)
        }
        .onHover { isHovering = $0 }
    }

    /// Activity列の固定ヘッダ。表示切り替えと操作も同じ行にまとめる。
    /// 最小幅ではタイトルのみを省き、タブと操作は常に残す。
    private func header(unreadCount: Int, archivedCount: Int) -> some View {
        GeometryReader { geometry in
            headerContent(
                unreadCount: unreadCount,
                archivedCount: archivedCount,
                showsTitle: geometry.size.width >= Self.titledHeaderMinWidth
            )
        }
        .padding(.horizontal, Metrics.headerInset)
        .frame(height: Metrics.barHeight)
    }

    /// 未読とアーカイブ済みの切り替えと操作群。アーカイブは履歴を削除しないため、
    /// 確認操作を挟まない。また、レイアウト移動を防ぐため、ホバーアイコンの領域は常に確保する。
    @ViewBuilder
    private func headerContent(
        unreadCount: Int,
        archivedCount: Int,
        showsTitle: Bool
    ) -> some View {
        let showsArchiveButton = selectedTab == .unread && unreadCount > 0 && isHovering

        HStack(spacing: 8) {
            if showsTitle {
                Text("アクティビティ")
                    .font(.heading)
                    .foregroundStyle(Color.textSecondary)
                    .fixedSize(horizontal: true, vertical: false)
                Spacer(minLength: 8)
            }

            ActivityTabButton(
                title: "未読",
                count: unreadCount,
                isSelected: selectedTab == .unread
            ) {
                selectedTab = .unread
            }
            ActivityTabButton(
                title: "アーカイブ",
                count: archivedCount,
                isSelected: selectedTab == .archived
            ) {
                selectedTab = .archived
            }

            if !showsTitle {
                Spacer(minLength: 8)
            }

            RowIconButton(
                symbol: "archivebox",
                help: "このチャンネルの未読をすべてアーカイブ"
            ) {
                controller.archiveTimeline(inChannel: state.effectiveSelectedChannelID)
            }
            .opacity(showsArchiveButton ? 1 : 0)
            .allowsHitTesting(showsArchiveButton)
            .accessibilityHidden(!showsArchiveButton)
            .accessibilityLabel("未読をすべてアーカイブ")

            ActivityToggleButton(isOn: true, action: onToggleActivity)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    /// アクティビティの一覧。選択中チャンネルにスコープされ、
    /// 複数クエリが同時に検出した同一イベントは1行に畳まれている。
    /// 発生日でグルーピング(今日/昨日/曜日/月日)して境界を掲げる(フィードのクエリ見出し
    /// と同じ罫線+`Font.heading`の文法。履歴は流し読みを前提とし、隠す価値のある単位でも
    /// ないため、折りたたみは持たない)
    private func list(_ entries: [TimelineEntry]) -> some View {
        ScrollView {
            // 通常のVStack。理由はサイドバー・フィードと同じ(SwiftUIのlivelock回避。
            // docs/freeze-diagnostics.md)。タイムラインは上限200件(TimelineStore.maxEvents)
            // のため、VStackで十分。
            // フィードと同じ文法で、行の区切りは行頭グリフ・種別ラベル・タイトル15pxの
            // リズムが担うため、行間にDividerを挟まない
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
    /// バケット: 今日 / 昨日 / 直近6日は曜日 / それ以前はM月D日(年をまたぐ場合は年も表示する)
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

    private enum ActivityTab: Hashable {
        case unread
        case archived
    }
}

/// アクティビティ内の表示切り替え。選択は面やアクセント色ではなく、文字と下線で示す。
private struct ActivityTabButton: View {
    let title: String
    let count: Int
    let isSelected: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 4) {
                Text(title)
                    .font(.annotationStrong)
                    .foregroundStyle(
                        isSelected || isHovering ? Color.textPrimary : Color.textTertiary
                    )
                Text("\(count)")
                    .font(.annotationStrong.monospacedDigit())
                    .foregroundStyle(
                        isSelected ? Color.textTertiary : Color.textQuaternary
                    )
            }
            .frame(height: 20)
            .overlay(alignment: .bottom) {
                Rectangle()
                    .fill(isSelected ? Color.textSecondary : Color.clear)
                    .frame(height: 1)
            }
            .contentShape(Rectangle())
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.plain)
        .onHover { isHovering = $0 }
        .accessibilityLabel("\(title) \(count)件")
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

/// アクティビティ行: イベント1件。タイトルとrepo#numberのクリックで該当PR/issueをブラウザで開く。
/// クエリ名は表示せず、複数クエリが同時に検出したイベントは1行に畳まれる。
/// コメントイベントは取得済みの抜粋を1行で添える。
struct ActivityRow: View {
    let entry: TimelineEntry

    var body: some View {
        let event = entry.event
        let repoLabel = event.number.map { "\(event.repository)#\($0)" } ?? event.repository
        return HoverRow { hovering in
            VStack(alignment: .leading, spacing: 3) {
                // 1行目: グリフ + 種別(左)+ Spacer + 相対時刻(右)。
                // 1行目の情報密度を下げ、時刻のみを右上に置くため、クエリ名は1行目から
                // 外した(2026-08-03。メタ行にも表示しない)。グリフを1行目のHStackに入れることで
                // 種別テキストとベースラインが揃う
                HStack(alignment: .firstTextBaseline, spacing: Metrics.glyphTextGap) {
                    glyph(event)
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text(Self.kindLabel(event))
                            .font(.annotationStrong)
                            .foregroundStyle(Color.textSecondary)
                        if let detail = Self.kindDetail(event) {
                            Text(detail)
                                .font(.annotation)
                                .foregroundStyle(Color.textTertiary)
                                .lineLimit(1)
                                .truncationMode(.tail)
                        }
                    }
                    Spacer(minLength: 6)
                    relativeTimeText(event.occurredAt)
                }
                // タイトル・抜粋・メタを1行目のテキストと縦に揃えるため、2行目以降はグリフ列の
                // 右へ寄せる。インデント幅 = グリフ列 + テキストとの間隔
                Group {
                    TitleLink(text: event.title, url: event.url)
                    if let excerpt = event.commentExcerpt, !excerpt.isEmpty {
                        Text("\(event.commentAuthor.map { "\($0): " } ?? "")\(excerpt)")
                            .font(.annotation)
                            .foregroundStyle(Color.textTertiary)
                            .lineLimit(1)
                    }
                    // メタ行は repo#number のみ。クエリ名は表示しない
                    // (2026-08-03: どのクエリが検出したかは行動判断に寄与しないため撤去。
                    // 複数クエリが同じイベントを検出した際の畳み込みロジックは維持)
                    RepoLink(text: repoLabel, url: event.url, rowHovered: hovering)
                }
                .padding(.leading, Metrics.glyphColumnWidth + Metrics.glyphTextGap)
            }
        }
    }


    /// 彩色は既存方針(色=要行動)に従う: CI失敗=赤、要修正=橙、承認=緑、他は灰(textSecondary)。
    /// グレー階層はPR/issue行のグリフと揃える(2026-07-31: 行間Divider廃止に合わせ、
    /// 行のリズムをグリフが担うためtextTertiaryから半歩立てた)。通知由来はreasonごとのアイコン
    @ViewBuilder
    private func glyph(_ event: TimelineEvent) -> some View {
        switch event.kind {
        case .newMatch:
            rowGlyph(Glyph.Event.newMatch, style: AnyShapeStyle(Color.textSecondary))
        case .ciFailed:
            // ItemRowsのfailureグリフと揃える(塗り円+背景色の×抜き、色は critical)
            rowGlyph(Glyph.CI.failure, style: AnyShapeStyle(Color.critical))
        case .ciRecovered:
            rowGlyph(Glyph.CI.success, style: AnyShapeStyle(Color.textSecondary))
        case .reviewApproved:
            rowGlyph(Glyph.Event.reviewApproved, style: AnyShapeStyle(Color.positive))
        case .changesRequested:
            rowGlyph(Glyph.Event.changesRequested, style: AnyShapeStyle(Color.caution))
        case .newComment:
            rowGlyph(Glyph.Event.newComment, style: AnyShapeStyle(Color.textSecondary))
        case .notification:
            rowGlyph(Self.reasonSymbol(event.reason ?? ""), style: AnyShapeStyle(Color.textSecondary))
        }
    }

    /// イベント種別の日本語ラベル。macOS通知(Notifier)の文言と揃える(2026-08-03:
    /// 「失敗・復旧」のみでは何が起きたか読み取れず、Notifierとの表記統一もユーザー要望)。
    /// 通知由来(レガシー)は主要reasonに専用ラベル、その他は「通知」
    static func kindLabel(_ event: TimelineEvent) -> String {
        switch event.kind {
        case .newMatch: "追加"
        case .ciFailed: "チェック失敗"
        case .ciRecovered: "チェック回復"
        case .reviewApproved: "承認"
        case .changesRequested: "修正リクエスト"
        case .newComment: "新しいコメント"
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

    /// ラベル右横の補足(誰が承認したか・何件失敗したか・誰のコメントか)。textTertiaryで
    /// 一段沈める(2026-08-03: ラベルのみでは分からない「主体・件数」を表示する)
    static func kindDetail(_ event: TimelineEvent) -> String? {
        switch event.kind {
        case .reviewApproved, .changesRequested:
            return event.approvedBy.map { "@\($0)" }
        case .ciFailed:
            return event.failedCheckCount.map { "\($0)件" }
        case .newComment:
            return event.commentAuthor.map { "@\($0)" }
        default:
            return nil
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

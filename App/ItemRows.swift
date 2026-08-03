import Core
import SwiftUI

// アイテム(クエリにマッチしたPR/issue)1件の行。クリックでブラウザの該当ページを開く。

/// PR行。checkを持つPRはメタ行の**checkサマリ**が展開の入口になる(領域で役割を分ける)
struct PullRequestRow: View {
    let pr: PullRequest
    /// check一覧を展開中か(状態は同一PRの重複表示間で共有するため、フィード側が持つ)
    let isChecksExpanded: Bool
    let onToggleChecks: () -> Void

    var body: some View {
        HoverRow { hovering in
            // spacing 4: 展開一覧が行本文から浮かない(タイトル→ラベルの行間3と同じ密度圏)
            VStack(alignment: .leading, spacing: 4) {
                // 行の見出し(グリフ+タイトル+ラベル+メタ)。ここをクリックすると
                // check展開をトグルする(checkを持つPRのみ。外部リンクは
                // RepoLinkのonTapGestureが横取りするので発火しない)
                HStack(alignment: .top, spacing: Metrics.glyphTextGap) {
                    leadingGlyph(hovering: hovering)
                    // 行の解剖: タイトル(+アバター)→ラベル→メタ。
                    // ラベルをメタの上に置くので、メタ行=行の最下行になり、
                    // 展開一覧がトリガー直下に開く
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(alignment: .top, spacing: Metrics.glyphTextGap) {
                            titleText(pr.title, dimmed: pr.isDraft)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            if !pr.reviewers.isEmpty {
                                ReviewerStack(reviewers: pr.reviewers, rowHovered: hovering)
                            }
                        }
                        if !pr.labels.isEmpty {
                            LabelChips(labels: pr.labels)
                        }
                        // メタ行: 左に RepoLink[· Draft]、右に [check summary] 時刻。
                        // 時刻は右端の固定位置に置く — 左クラスターがhoverでRepoLinkの
                        // 外部リンクアイコン分だけ広がっても、Spacerが吸収して右クラスターは
                        // 動かない(時刻の位置が安定する。2026-08-03ユーザー要望)
                        HStack(alignment: .center, spacing: 6) {
                            metaLine(
                                RepoLink(
                                    text: "\(pr.repository)#\(pr.number)",
                                    url: pr.url,
                                    rowHovered: hovering
                                ),
                                rest: pr.isDraft ? [metaText("Draft")] : []
                            )
                            Spacer(minLength: 6)
                            // CheckSummaryはアイコン+数字を視覚中央で並べる部品なので、
                            // 隣の時刻テキストと合わせる基準は`.firstTextBaseline`ではなく`.center`
                            HStack(alignment: .center, spacing: 8) {
                                if !pr.checks.isEmpty {
                                    CheckSummary(checks: pr.checks)
                                }
                                relativeTimeText(pr.updatedAt)
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .contentShape(Rectangle())
                .onTapGesture {
                    if !pr.checks.isEmpty { onToggleChecks() }
                }
                // 展開一覧: 左界の縦レールが包含を示す(サイドバーのツリーレールと
                // 同じ言語)。レールはテキスト・Dividerと同じtextRailに載せ、内容は
                // その右へ退避(レール右端40+間隔6でcheck行の左端46、グリフ52)。
                if isChecksExpanded, !pr.checks.isEmpty {
                    CheckList(pr: pr)
                        .padding(.leading, 14)
                        .overlay(alignment: .leading) {
                            RoundedRectangle(cornerRadius: Radius.rail)
                                .fill(.quaternary)
                                .frame(width: Metrics.railWidth)
                                .padding(.leading, 6)
                                .padding(.vertical, 3)
                        }
                        .padding(.leading, 22)
                }
            }
        }
    }

    /// 行頭のグリフ。通常はCI状態、行ホバー中(かつcheckを持つPR)は開閉シェブロンに
    /// 切り替わる — 展開の入口が行全体になったので、そのアフォーダンスをここが担う。
    /// 彩色は失敗のみ。成功・保留は灰色に沈めて「色 = 要行動」を保つ。
    /// CI未実行(none)は空円で示す — 空白はグリフ列を欠けたまま並ばせ、行の頭が揃わない
    @ViewBuilder
    private func leadingGlyph(hovering: Bool) -> some View {
        if hovering, !pr.checks.isEmpty {
            // 行ホバー時の開閉シェブロン。クエリ見出しと同じ言語(閉=右向き→開=下向き)。
            // フォントは`.rowGlyph`(14pt regular)に完全に揃える — semiboldにすると
            // chevronの細い線が太って周辺のcircleグリフより大きく見える
            rowGlyph(
                isChecksExpanded ? "chevron.down" : "chevron.right",
                style: AnyShapeStyle(Color.textSecondary)
            )
        } else {
            switch pr.ciState {
            case .failure, .error:
                rowGlyph("xmark.circle.fill", style: AnyShapeStyle(Color.critical))
            case .success:
                rowGlyph("checkmark.circle", style: AnyShapeStyle(Color.textSecondary))
            case .pending, .expected:
                rowGlyph("circle.dotted", style: AnyShapeStyle(Color.textSecondary))
            case .none:
                rowGlyph("circle", style: AnyShapeStyle(Color.textTertiary))
            }
        }
    }
}

/// Issue行。行の解剖はPR行と同じ順(タイトル→ラベル→メタ)
struct IssueRow: View {
    let issue: Issue

    var body: some View {
        HoverRow { hovering in
            HStack(alignment: .top, spacing: Metrics.glyphTextGap) {
                rowGlyph("smallcircle.filled.circle", style: AnyShapeStyle(Color.textSecondary))
                VStack(alignment: .leading, spacing: 3) {
                    titleText(issue.title)
                    if !issue.labels.isEmpty {
                        LabelChips(labels: issue.labels)
                    }
                    HStack(alignment: .center, spacing: 6) {
                        metaLine(
                            RepoLink(
                                text: "\(issue.repository)#\(issue.number)",
                                url: issue.url,
                                rowHovered: hovering
                            ),
                            rest: []
                        )
                        Spacer(minLength: 6)
                        relativeTimeText(issue.updatedAt)
                    }
                }
            }
        }
    }
}

/// ラベルチップ: PR/issue行の3行目に出すラベルの一覧。色はドットで示し、チップ自体は静かに保つ。
struct LabelChips: View {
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
                        .font(.annotationStrong)
                        .foregroundStyle(Color.textSecondary)
                        .lineLimit(1)
                }
                .padding(.horizontal, Metrics.controlPaddingH)
                .padding(.vertical, 2)
                .background(Color.chipFill, in: Capsule())
            }
            if labels.count > Self.maxChips {
                Text("+\(labels.count - Self.maxChips)")
                    .font(.annotationStrong)
                    .monospacedDigit()
                    .foregroundStyle(Color.textTertiary)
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

/// レビュワースタック: レビュー済みは通常表示+状態リング(承認=緑/要修正=橙)、
/// 依頼中(再依頼含む)は半透明。重ねて並べ、多い場合は+Nで省略する。
struct ReviewerStack: View {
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
                    .font(.annotationStrong)
                    .monospacedDigit()
                    .foregroundStyle(Color.textSecondary)
                    .padding(.leading, 8)
            }
        }
        // アバター(20px)がタイトル行の高さを押し広げないよう、レイアウト高を
        // タイトル1行(15pt≈18px)に固定する。はみ出しは上下1pxずつ余白へ逃がす
        .frame(height: 18)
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
        .frame(width: Metrics.avatarSize, height: Metrics.avatarSize)
        .clipShape(Circle())
        // 重なりの境界: 背景色の縁取りの上に状態リングを重ねる(重ねても弧が見えて状態が分かる)
        .overlay(Circle().stroke(Color.panelBackground, lineWidth: Metrics.avatarStroke))
        .overlay {
            // 行ホバー中は背景がrowHoverFillで塗られるので、縁取りにも同じ色を重ねて合成色を一致させる
            if rowHovered {
                Circle().stroke(Color.rowHoverFill, lineWidth: Metrics.avatarStroke)
            }
        }
        .overlay {
            if let ringColor {
                Circle().stroke(ringColor, lineWidth: Metrics.reviewerRing)
            }
        }
        .opacity(reviewer.state == .requested ? 0.4 : 1)
        .help(helpText)
    }

    /// レビュー結果を示すリング色(承認=緑 / 要修正=橙 / コメント=灰、依頼中=なし)
    private var ringColor: Color? {
        switch reviewer.state {
        case .approved: .positive
        case .changesRequested: .caution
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

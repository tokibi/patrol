import AppKit
import Core
import SwiftUI

// checkサマリとcheck一覧。PR行の行頭CIグリフ(集約値)の内訳を、行内の展開で見せる。

/// checkサマリ: PR行のメタ行右端(行の右下)に常設する、展開一覧と同じ
/// 状態グリフ+件数の対の列(`✗2 ◌1 ✓8`)。ラベル文字は持たない —
/// 数字の意味は隣のグリフが自己記述し、合計は全状態の和として読める。
/// クリックするとメタ行の直下(=行の末尾)に一覧が開く。
/// シェブロンは対の左でクエリ見出しと同じ開閉言語(閉=右向き→開=下向き)、
/// **行ホバー時のみ**出す(常設の状態表示は件数の対が担う)。
/// 常時塗りにしない — 深度戦略(面を持たない)に反し、ラベルチップと
/// 同じ服になって開閉操作がタグに化けるため(面はhover時のみ)。
/// 赤いビーコンは行頭のCIグリフに一本化するため、ここは全てグレー階層。
/// 行クリック(ブラウザ遷移)と役割を分けるため、check一覧の展開はこのボタンだけが入口
struct CheckSummary: View {
    let checks: [PullRequest.Check]
    let isExpanded: Bool
    let rowHovered: Bool
    let onToggle: () -> Void

    @State private var isHovering = false

    /// 状態グリフと件数の対。一覧と同じ要行動順で、0件の状態は出さない。
    /// 成功・失敗は素のグリフ(小さくても潰れない)、他は一覧と同じ円形
    private var segments: [(symbol: String, count: Int)] {
        let pairs: [(PullRequest.Check.State, String)] = [
            (.failure, "xmark"),
            (.pending, "circle.dotted"),
            (.cancelled, "stop.circle"),
            (.success, "checkmark"),
            (.skipped, "minus.circle"),
        ]
        return pairs.compactMap { state, symbol in
            let count = checks.count { $0.state == state }
            return count > 0 ? (symbol, count) : nil
        }
    }

    var body: some View {
        Button(action: onToggle) {
            HStack(spacing: 6) {
                // leading配置なのでクエリ見出しと同じ開閉言語(閉=右向き→開=下向き)。
                // サイズはアプリ内ランプの末端(sectionChevron→channelChevron→summaryChevron)。
                // 幅を常に確保し不透明度で出し入れする(ifでの出現は右詰めの対を
                // 横へズラす。空きはSpacer側に落ちるので非ホバー時も目立たない)
                Image(systemName: "chevron.right")
                    .font(.summaryChevron)
                    .foregroundStyle(Color.textSecondary)
                    .rotationEffect(isExpanded ? .degrees(90) : .zero)
                    .opacity(rowHovered ? 1 : 0)
                ForEach(segments, id: \.symbol) { segment in
                    HStack(spacing: 2) {
                        Image(systemName: segment.symbol)
                            .font(.summaryGlyph)
                        Text("\(segment.count)")
                            .font(.annotationStrong)
                            .monospacedDigit()
                    }
                    .foregroundStyle(Color.textSecondary)
                }
            }
            .padding(.horizontal, Metrics.controlPaddingH)
            .padding(.vertical, Metrics.controlPaddingV)
            .background(
                isHovering ? Color.controlHoverFill : Color.clear,
                in: RoundedRectangle(cornerRadius: Radius.inline)
            )
            .contentShape(RoundedRectangle(cornerRadius: Radius.inline))
        }
        .buttonStyle(.plain)
        // メタ行で幅が競っても件数を潰さない
        .fixedSize()
        // ホバー面のpadding(縦3)はレイアウト高に影響させない(面は視覚のみ)。
        // 帯が膨らむとメタ行が縦に太り、ラベル無し行でタイトルとメタの間が空く
        .padding(.vertical, -Metrics.controlPaddingV)
        .onHover { isHovering = $0 }
        .help(isExpanded ? "checkを隠す" : "checkの一覧を表示")
    }
}

/// check一覧: 展開したPRのcheckの内訳(要行動順に整列済み)。インデントは呼び出し側のcheck領域が持つ。
/// 状態ごとの塊に見出し+間隙を置いてグループを示す
struct CheckList: View {
    let pr: PullRequest

    var body: some View {
        // 整列済み(GitHubClientのtriageRank)なので連続する同状態の並び=グループ
        let groups: [[PullRequest.Check]] = pr.checks.reduce(into: []) { acc, check in
            if acc.last?.last?.state == check.state {
                acc[acc.count - 1].append(check)
            } else {
                acc.append([check])
            }
        }
        return VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(groups.enumerated()), id: \.offset) { _, group in
                VStack(alignment: .leading, spacing: 2) {
                    if let state = group.first?.state {
                        // グループ見出し。行内容(グリフ列)の左端に揃える。
                        // check行の名前の一段下・secondary(tertiaryは間隙の中で埋没する)
                        Text(Self.stateLabel(state))
                            .font(.annotationHeading)
                            .foregroundStyle(Color.textSecondary)
                            .padding(.horizontal, Metrics.controlPaddingH)
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(group.enumerated()), id: \.offset) { _, check in
                            CheckRow(check: check)
                        }
                    }
                }
            }
            if pr.checksTotalCount > pr.checks.count {
                CheckListMoreRow(
                    count: pr.checksTotalCount - pr.checks.count,
                    url: pr.url.appendingPathComponent("checks")
                )
            }
        }
    }

    /// check一覧のグループ見出し。GitHub公式のステータス名(Checks APIのconclusion /
    /// commit statusのstate)を英語のまま使う — GitHubの用語なので翻訳しない。
    /// pendingはqueued/in_progress等の未完了を束ねたバケットだが、代表名はPending
    static func stateLabel(_ state: PullRequest.Check.State) -> String {
        switch state {
        case .success: "Success"
        case .failure: "Failure"
        case .pending: "Pending"
        case .skipped: "Skipped"
        case .cancelled: "Cancelled"
        }
    }
}

/// check行: check一覧の1行。クリックでジョブの結果ページ(detailsUrl/targetUrl)をブラウザで開く。
/// 結果ページを持たないcheck(targetUrl無しのcommit status)は操作に見せない
struct CheckRow: View {
    let check: PullRequest.Check

    @State private var isHovering = false

    var body: some View {
        if let url = check.url {
            Button {
                NSWorkspace.shared.open(url)
            } label: {
                label(showsOpenIcon: isHovering)
            }
            .buttonStyle(.plain)
            .background(
                isHovering ? Color.rowHoverFill : Color.clear,
                in: RoundedRectangle(cornerRadius: Radius.inline)
            )
            .onHover { isHovering = $0 }
            .help("ジョブの結果をブラウザで開く")
        } else {
            label(showsOpenIcon: false)
        }
    }

    private func label(showsOpenIcon: Bool) -> some View {
        HStack(spacing: 6) {
            Image(systemName: stateSymbol)
                // 行頭グリフ(14pt)より一段小さく、内訳であることを大きさで示す
                .font(.inlineIcon)
                .foregroundStyle(stateStyle)
                .frame(width: 14)
            Text(check.name)
                .font(.supportText)
                .foregroundStyle(Color.textSecondary)
                .lineLimit(1)
                .truncationMode(.middle)
            Spacer(minLength: 0)
            Image(systemName: "arrow.up.right")
                .font(.linkOutGlyph)
                .foregroundStyle(Color.textTertiary)
                .opacity(showsOpenIcon ? 1 : 0)
        }
        .padding(.horizontal, Metrics.controlPaddingH)
        .padding(.vertical, Metrics.controlPaddingV)
        .contentShape(RoundedRectangle(cornerRadius: Radius.inline))
    }

    /// スキップは横棒(minus) — 斜線(slash)は小サイズで成功のチェックと紛れる
    private var stateSymbol: String {
        switch check.state {
        case .success: "checkmark.circle"
        case .failure: "xmark.circle.fill"
        case .pending: "circle.dotted"
        case .skipped: "minus.circle"
        case .cancelled: "stop.circle"
        }
    }

    /// 失敗=赤・成功=緑、他はグレー階層。展開一覧はユーザーが意図して開く
    /// 詳細ビューなので状態色を灯す(集約側=行頭CIグリフ・サマリは従来どおり
    /// グレー+赤のみ。「色=要行動」の原則はそちらで維持する)
    private var stateStyle: AnyShapeStyle {
        switch check.state {
        case .failure: AnyShapeStyle(Color.critical)
        case .success: AnyShapeStyle(Color.positive)
        default: AnyShapeStyle(Color.textTertiary)
        }
    }
}

/// 取得上限(100件)で切れた分への入口。PRのChecksタブをブラウザで開く。
struct CheckListMoreRow: View {
    let count: Int
    let url: URL

    @State private var isHovering = false

    var body: some View {
        Button {
            NSWorkspace.shared.open(url)
        } label: {
            HStack(spacing: 6) {
                // グリフ列ぶん空けてcheck名の左端に揃える
                Color.clear.frame(width: 14, height: 1)
                Text("残り\(count)件をGitHubで表示")
                    .font(.supportText)
                    .foregroundStyle(Color.textSecondary)
                Spacer(minLength: 0)
                Image(systemName: "arrow.up.right")
                    .font(.linkOutGlyph)
                    .foregroundStyle(Color.textTertiary)
                    .opacity(isHovering ? 1 : 0)
            }
            .padding(.horizontal, Metrics.controlPaddingH)
            .padding(.vertical, Metrics.controlPaddingV)
            .contentShape(RoundedRectangle(cornerRadius: Radius.inline))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.rowHoverFill : Color.clear,
            in: RoundedRectangle(cornerRadius: Radius.inline)
        )
        .onHover { isHovering = $0 }
    }
}

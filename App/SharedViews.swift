import AppKit
import SwiftUI

// 複数のペインで使う共有部品。用語は docs/ubiquitous-language.md の「行と部品」に対応する。

/// ホバー行: hover背景と、contentへホバー状態の受け渡しを担う基底。
/// **行クリックではURLを開かない** — 明示的なリンクはメタ行の`RepoLink`が担う(2026-07-31)。
/// content内のホバー状態は、ホバー時のみの操作表示・アバター縁取りの背景色補正・
/// `RepoLink`の外部リンクアイコン出し入れなどに使う
struct HoverRow<Content: View>: View {
    @ViewBuilder let content: (Bool) -> Content

    @State private var isHovering = false

    var body: some View {
        content(isHovering)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Metrics.rowPadding)
            .padding(.vertical, Metrics.rowPadding)
            .background(
                isHovering ? Color.rowHoverFill : Color.clear,
                in: RoundedRectangle(cornerRadius: Radius.row)
            )
            .onHover { isHovering = $0 }
    }
}

/// 行の一覧をインセットDividerで区切って並べる。
/// 空のときはemptyTextを行テキストの開始位置(textRail)に揃えて出す(nilなら何も出さない)
struct DividedRows<Item: Identifiable, Row: View>: View {
    let items: [Item]
    var emptyText: String?
    @ViewBuilder let row: (Item) -> Row

    var body: some View {
        if items.isEmpty {
            if let emptyText {
                Text(emptyText)
                    .font(.supportText)
                    .foregroundStyle(Color.textTertiary)
                    .padding(.leading, Metrics.textRail)
                    .padding(.top, 8)
            }
        } else {
            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                if index > 0 {
                    // 行の区切りは余白ではなくインセット付きDividerで示す(テキストの先頭に揃える)
                    Divider()
                        .padding(.leading, Metrics.textRail)
                }
                row(item)
            }
        }
    }
}

/// 行内の小さな操作アイコン。
struct RowIconButton: View {
    let symbol: String
    let help: String
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.controlIcon)
                .foregroundStyle(isHovering ? AnyShapeStyle(Color.textSecondary) : AnyShapeStyle(Color.textTertiary))
                .frame(width: 22, height: 22)
                .contentShape(RoundedRectangle(cornerRadius: Radius.control))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.controlHoverFill : Color.clear,
            in: RoundedRectangle(cornerRadius: Radius.control)
        )
        .onHover { isHovering = $0 }
        .help(help)
    }
}

/// ダイアログフッタの削除ボタン(2段階確認)。通常は赤テキストだけに沈め、確認中は
/// 柔らかい赤の面で「もう一度」を示す、削除確認用の共通ボタン。
/// 確認状態は4秒で自動解除。confirmationDialogは枠なしパネル内で不安定なため自前描画
struct DeleteConfirmButton: View {
    let help: String
    let onConfirm: () -> Void

    @State private var confirming = false

    var body: some View {
        Button {
            if confirming {
                onConfirm()
            } else {
                confirming = true
            }
        } label: {
            DestructiveButtonLabel(title: confirming ? "本当に削除する" : "削除...", emphasized: confirming)
        }
        .buttonStyle(.plain)
        .help(confirming ? "もう一度クリックで確定" : help)
        .task(id: confirming) {
            guard confirming else { return }
            try? await Task.sleep(for: .seconds(4))
            confirming = false
        }
    }
}

/// 削除系ボタンのラベル。通常は赤テキストだけに沈め、確定の直前(emphasized)は
/// 柔らかい赤の面で示す。無効時は薄くする(plainスタイルは独自色を自動で減光しないため)
struct DestructiveButtonLabel: View {
    let title: String
    var emphasized = false

    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Text(title)
            .font(.supportText)
            .foregroundStyle(emphasized ? Color.criticalStrong : Color.critical)
            .padding(.horizontal, 8)
            .padding(.vertical, Metrics.controlPaddingV)
            .background(emphasized ? Color.critical.opacity(0.10) : Color.clear, in: Capsule())
            .contentShape(Capsule())
            .opacity(isEnabled ? 1 : 0.4)
    }
}

/// 見出し・ヘッダの控えめなアイコンボタン。通常はtertiary、ホバーで浮き上がる。
struct FooterIconButton: View {
    let symbol: String
    let help: String
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.inlineIcon)
                .foregroundStyle(isHovering ? AnyShapeStyle(Color.textSecondary) : AnyShapeStyle(Color.textTertiary))
                .frame(width: 24, height: 24)
                .contentShape(RoundedRectangle(cornerRadius: Radius.control))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.rowHoverFill : Color.clear,
            in: RoundedRectangle(cornerRadius: Radius.control)
        )
        .onHover { isHovering = $0 }
        .help(help)
    }
}

// MARK: - テキスト部品

/// 行タイトル(PR/Issue/Activity)。URLを持てば `RepoLink` と同じ流儀で
/// クリック可能なリンクになる: テキストホバーで下線+ポインタカーソル、
/// クリックで `NSWorkspace.shared.open`。URLなし(呼び側が nil を渡した場合)は
/// 単なるテキストとしてふるまう。日本語タイトルは文末に要点が来ることが多いので
/// 2行まで許容する
struct TitleLink: View {
    let text: String
    let url: URL?
    /// Draft PR などタイトルを一段沈める場合に true
    var dimmed: Bool = false

    @State private var isTextHovered = false

    var body: some View {
        // contentShape は敢えて指定しない: 呼び出し側で `.frame(maxWidth: .infinity)`
        // でタイトルの枠を右に伸ばしているため、Rectangle を敷くと 2 行目の右側の
        // 空白まで反応してしまう(2026-08-04ユーザー指摘)。指定なしなら SwiftUI Text の
        // 既定に任せ、文字グリフの外にはホバー・タップが漏れない
        Text(text)
            .font(.rowTitle)
            .foregroundStyle(dimmed ? AnyShapeStyle(Color.textSecondary) : AnyShapeStyle(Color.textPrimary))
            .underline(isTextHovered && url != nil)
            .lineLimit(2)
            .onHover { hovering in
                guard url != nil else { return }
                isTextHovered = hovering
                if hovering {
                    NSCursor.pointingHand.push()
                } else {
                    NSCursor.pop()
                }
            }
            .onTapGesture {
                if let url { NSWorkspace.shared.open(url) }
            }
    }
}

/// メタ行: 左端のRepoLink(クリック可能な `repo#number`)+ `·` 区切りの残りパーツ。
/// 残りはText連結なので一続きに切り詰まる(切り詰めるのはテール)
func metaLine<Link: View>(_ link: Link, rest: [Text]) -> some View {
    HStack(alignment: .firstTextBaseline, spacing: 0) {
        link
        if !rest.isEmpty {
            let separator = Text(" · ").foregroundStyle(Color.textQuaternary)
            rest.reduce(nil as Text?) { acc, part in
                if let acc { return acc + separator + part }
                return separator + part
            }?
            .lineLimit(1)
            .truncationMode(.tail)
        }
    }
}

/// メタ行の左端に置く**外部リンク付きテキスト**。行全体のクリックは廃止したため、
/// リンクへの入口はこの部品に集約する:
/// - テキストをホバーすると下線+ポインタカーソル、クリックでURLを開く
/// (2026-08-04: 行ホバー時の `arrow.up.right` アイコンは撤去。リンクである
///  ことはテキストホバー時の下線+カーソルで十分伝わる。右隣の要素が横に
///  ズレる要因も同時に消える。`rowHovered` 引数は互換のため残置)
struct RepoLink: View {
    let text: String
    let url: URL?
    let rowHovered: Bool

    @State private var isTextHovered = false

    var body: some View {
        Text(text)
            .font(.annotation)
            .foregroundStyle(Color.textSecondary)
            .underline(isTextHovered && url != nil)
            .contentShape(Rectangle())
            .onHover { hovering in
                guard url != nil else { return }
                isTextHovered = hovering
                if hovering {
                    NSCursor.pointingHand.push()
                } else {
                    NSCursor.pop()
                }
            }
            .onTapGesture {
                if let url { NSWorkspace.shared.open(url) }
            }
    }
}

/// メタ行の部品(リポジトリ#番号・クエリ名など)
func metaText(_ string: String) -> Text {
    Text(string)
        .font(.annotation)
        .foregroundStyle(Color.textSecondary)
}

/// メタ行の相対時刻
func relativeTimeText(_ date: Date) -> Text {
    Text(date, format: .relative(presentation: .named))
        .font(.annotation)
        .foregroundStyle(Color.textTertiary)
}

/// 行頭グリフ。全シンボル一律14pt(SF Symbolsの標準的な光学バランスに任せる。
/// シンボルごとの実寸差はあるが、ptの個別補正はメンテ負債になるためしない)
func rowGlyph(_ systemName: String, style: AnyShapeStyle) -> some View {
    Image(systemName: systemName)
        .font(.rowGlyph)
        .foregroundStyle(style)
        .frame(width: Metrics.glyphColumnWidth)
        .padding(.top, 1)
}

/// パレットレンダの行頭グリフ(2色分けシンボル)。**背景の円は薄く、記号は少し濃く**の
/// バッジ風に使う(CI失敗の`xmark.circle.fill`が典型)。単色の`rowGlyph`より柔らかい
/// 存在感になり、一覧の中で刺さりすぎない
func rowGlyph(_ systemName: String, primary: Color, secondary: Color) -> some View {
    Image(systemName: systemName)
        .symbolRenderingMode(.palette)
        .foregroundStyle(primary, secondary)
        .font(.rowGlyph)
        .frame(width: Metrics.glyphColumnWidth)
        .padding(.top, 1)
}

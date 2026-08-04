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

/// 行タイトル。日本語タイトルは文末に要点が来ることが多いので2行まで許容する
func titleText(_ title: String, dimmed: Bool = false) -> some View {
    Text(title)
        .font(.rowTitle)
        .foregroundStyle(dimmed ? AnyShapeStyle(Color.textSecondary) : AnyShapeStyle(Color.textPrimary))
        .lineLimit(2)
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
/// リンクへの入口はこの部品に集約する(2026-07-31):
/// - 行ホバー中は右横に外部リンクアイコン(`arrow.up.right`、textTertiary)を出す。
///   出し入れは**不透明度**で行い、非ホバー時もアイコン分の幅を確保する(2026-08-04:
///   ラベル/Draft注記など右隣要素の横シフトを止める。以前は `·` 区切りとの兼ね合いで
///   条件付きレンダにしていたが、メタ行から `·` を廃した後は幅確保が正解)
/// - テキスト自体をホバーすると下線+ポインタカーソル、クリックでURLを開く
struct RepoLink: View {
    let text: String
    let url: URL?
    let rowHovered: Bool

    @State private var isTextHovered = false

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 3) {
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
            Image(systemName: "arrow.up.right")
                .font(.linkOutGlyph)
                .foregroundStyle(Color.textTertiary)
                .opacity(rowHovered && url != nil ? 1 : 0)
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

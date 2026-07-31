import AppKit
import SwiftUI

// 複数のペインで使う共有部品。用語は docs/ubiquitous-language.md の「行と部品」に対応する。

/// ホバー行: hover背景を持ち、クリックでURLをブラウザで開く行の基底。
/// contentにはホバー状態を渡す(ホバー時のみの操作表示・アバター縁取りの背景色補正に使う)。
/// 行はonTapGestureなので、content内のButton(checkサマリ等)が優先される
struct HoverRow<Content: View>: View {
    let url: URL?
    @ViewBuilder let content: (Bool) -> Content

    @State private var isHovering = false

    var body: some View {
        content(isHovering)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Metrics.rowPadding)
            .padding(.vertical, Metrics.rowPadding)
            .contentShape(RoundedRectangle(cornerRadius: Radius.row))
            .onTapGesture {
                if let url {
                    NSWorkspace.shared.open(url)
                }
            }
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

/// メタ行: 部品を `·` 区切りで連結した注釈行
func metaLine(_ parts: [Text]) -> some View {
    parts
        .reduce(nil as Text?) { joined, part in
            joined.map { $0 + Text(" · ").foregroundStyle(Color.textQuaternary) + part } ?? part
        }
        .map {
            $0.lineLimit(1)
                .truncationMode(.middle)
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

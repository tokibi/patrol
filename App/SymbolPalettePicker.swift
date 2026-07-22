import SwiftUI

/// フィルタ・チャンネルの編集で共用するSF Symbolパレット。
/// メニューバーでも判別しやすい、塗りの少ないシンプルな図像に絞ってある。
struct SymbolPalettePicker: View {
    @Binding var selection: String

    var body: some View {
        LazyVGrid(
            columns: Array(repeating: GridItem(.fixed(30), spacing: 4), count: 8),
            alignment: .leading,
            spacing: 4
        ) {
            ForEach(Self.palette, id: \.self) { symbol in
                Button {
                    selection = symbol
                } label: {
                    Image(systemName: symbol)
                        .font(.system(size: 13))
                        .frame(width: 28, height: 28)
                        .background(
                            selection == symbol
                                ? Color.accentColor.opacity(0.25)
                                : Color.clear,
                            in: RoundedRectangle(cornerRadius: 6)
                        )
                }
                .buttonStyle(.plain)
                .help(symbol)
            }
        }
    }

    static let palette = [
        "tray.full", "eye", "paperplane", "smallcircle.filled.circle",
        "checkmark.circle", "exclamationmark.circle", "flag", "star",
        "tag", "bookmark", "bolt", "flame",
        "person.2", "bubble.left", "shippingbox", "hammer",
        "ladybug", "curlybraces", "terminal", "wrench.adjustable",
        "arrow.triangle.branch", "clock", "calendar", "folder",
        "doc.text", "envelope", "lock", "key",
        "server.rack", "cpu", "leaf", "sparkles",
    ]
}

// Scratch: line heights SwiftUI gives to the fonts the panel uses, for Latin, Japanese and mixed text,
// one line and two lines. Run: swiftc -O measure-fonts.swift -o /tmp/measure-fonts && /tmp/measure-fonts
import AppKit
import SwiftUI

@MainActor
func height(_ text: String, _ font: Font, width: CGFloat? = nil, lines: Int? = nil) -> CGSize {
    let t = Text(text).font(font).lineLimit(lines)
    let view: AnyView = width.map { AnyView(t.frame(width: $0, alignment: .leading).fixedSize(horizontal: false, vertical: true)) } ?? AnyView(t.fixedSize())
    let hosting = NSHostingView(rootView: view)
    return hosting.fittingSize
}

@MainActor
func run() {
    _ = NSApplication.shared
    let fonts: [(String, Font)] = [
        ("12 regular", .system(size: 12)), ("12 medium", .system(size: 12, weight: .medium)),
        ("12 semibold", .system(size: 12, weight: .semibold)),
        ("13 regular", .system(size: 13)), ("13 medium", .system(size: 13, weight: .medium)),
        ("13 semibold", .system(size: 13, weight: .semibold)),
        ("14 regular", .system(size: 14)), ("14 medium", .system(size: 14, weight: .medium)),
        ("14 semibold", .system(size: 14, weight: .semibold)),
    ]
    let samples = [("latin", "Agjpq0123"), ("ja", "あいう漢字ひらがな"), ("mixed", "Blobをダウンロード"), ("digits", "12"), ("sym", "@user")]
    print("one-line height (fittingSize.height) / width of sample")
    for (n, f) in fonts {
        var row = n.padding(toLength: 14, withPad: " ", startingAt: 0)
        for (sn, s) in samples { let sz = height(s, f); row += String(format: " %@=%.2f(w%.2f)", sn, sz.height, sz.width) }
        print(row)
    }
    print("two-line wrapped (width 200)")
    let long = "検索結果の一覧を更新する前に、保存済みのフィルター条件をサーバーから読み直さないようにする"
    let longMixed = "feat(sync): API の利用者に、全員の承認を得た間だけ通知を送る Worker HTTP"
    for (n, f) in fonts where n.hasPrefix("14 medium") || n.hasPrefix("13 regular") || n.hasPrefix("12 regular") {
        let a = height(long, f, width: 200, lines: 2), b = height(longMixed, f, width: 200, lines: 2), c = height(long, f, width: 2000, lines: 2)
        print(n, "ja2:", a.height, "mixed2:", b.height, "ja-1line:", c.height)
    }
    // NSFont metrics for reference
    for (n, size, w) in [("12", 12.0, NSFont.Weight.regular), ("13", 13, .regular), ("14", 14, .medium)] {
        let f = NSFont.systemFont(ofSize: size, weight: w)
        let lm = NSLayoutManager()
        print("NSFont", n, f.fontName, "asc", f.ascender, "desc", f.descender, "lead", f.leading, "lineHeight(LM)", lm.defaultLineHeight(for: f), "capH", f.capHeight, "xH", f.xHeight)
    }
}
MainActor.assumeIsolated { run() }

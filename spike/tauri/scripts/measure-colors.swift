// Scratch: prints the real sRGB components of every colour the Patrol panel views use, under
// .aqua and .darkAqua. Run: swiftc -O measure-colors.swift -o /tmp/measure-colors && /tmp/measure-colors
import AppKit
import SwiftUI

func rgba(_ c: NSColor) -> (Double, Double, Double, Double) {
    let s = c.usingColorSpace(.sRGB) ?? c
    return (Double(s.redComponent), Double(s.greenComponent), Double(s.blueComponent), Double(s.alphaComponent))
}

func fmt(_ t: (Double, Double, Double, Double)) -> String {
    let r = Int((t.0 * 255).rounded()), g = Int((t.1 * 255).rounded()), b = Int((t.2 * 255).rounded())
    return String(format: "rgba(%3d, %3d, %3d, %.4f)   [%.5f %.5f %.5f]", r, g, b, t.3, t.0, t.1, t.2)
}

let appearances: [(String, NSAppearance.Name, ColorScheme)] = [
    ("aqua", .aqua, .light), ("darkAqua", .darkAqua, .dark),
]

@MainActor
func measureNS(_ name: String, _ color: NSColor, _ appearance: NSAppearance) -> String {
    var out = ""
    appearance.performAsCurrentDrawingAppearance { out = fmt(rgba(color)) }
    return "  NS  \(name.padding(toLength: 34, withPad: " ", startingAt: 0)) \(out)"
}

@MainActor
func measureSwiftUI(_ name: String, _ color: Color, _ scheme: ColorScheme) -> String {
    var env = EnvironmentValues()
    env.colorScheme = scheme
    let r = color.resolve(in: env)
    let t = (Double(r.red), Double(r.green), Double(r.blue), Double(r.opacity))
    return "  SUI \(name.padding(toLength: 34, withPad: " ", startingAt: 0)) \(fmt(t))"
}

/// Renders a ShapeStyle (hierarchical / .separator) over a transparent background and reads the
/// straight-alpha pixel back.
@MainActor
func measureStyle<S: ShapeStyle>(_ name: String, _ style: S, _ scheme: ColorScheme, over: Color? = nil) -> String {
    let view = Rectangle().fill(style).frame(width: 8, height: 8)
        .foregroundStyle(Color.primary)
        .background(over ?? Color.clear)
        .environment(\.colorScheme, scheme)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 1
    renderer.isOpaque = false
    guard let cg = renderer.cgImage else { return "  STY \(name): render failed" }
    let rep = NSBitmapImageRep(cgImage: cg)
    guard let c = rep.colorAt(x: 4, y: 4)?.usingColorSpace(.sRGB) else { return "  STY \(name): no pixel" }
    return "  STY \(name.padding(toLength: 34, withPad: " ", startingAt: 0)) \(fmt(rgba(c)))" + (over != nil ? "  (composited)" : "")
}

@MainActor
func run() {
    _ = NSApplication.shared
    for (label, aname, scheme) in appearances {
        let appearance = NSAppearance(named: aname)!
        print("=== \(label) ===")
        let ns: [(String, NSColor)] = [
            ("labelColor", .labelColor), ("secondaryLabelColor", .secondaryLabelColor),
            ("tertiaryLabelColor", .tertiaryLabelColor), ("quaternaryLabelColor", .quaternaryLabelColor),
            ("separatorColor", .separatorColor), ("windowBackgroundColor", .windowBackgroundColor),
            ("underPageBackgroundColor", .underPageBackgroundColor),
            ("controlBackgroundColor", .controlBackgroundColor),
            ("controlAccentColor", .controlAccentColor),
            ("systemOrange", .systemOrange), ("systemGreen", .systemGreen), ("systemRed", .systemRed),
            ("systemGray", .systemGray), ("gridColor", .gridColor),
        ]
        for (n, c) in ns { print(measureNS(n, c, appearance)) }
        let sui: [(String, Color)] = [
            ("Color.primary", .primary), ("Color.secondary", .secondary), ("Color.orange", .orange),
            ("Color.green", .green), ("Color.gray", .gray), ("Color.red", .red), ("Color.black", .black),
            ("Color.accentColor", .accentColor),
            ("Color(nsColor: windowBackground)", Color(nsColor: .windowBackgroundColor)),
            ("Color.primary.opacity(0.94)", Color.primary.opacity(0.94)),
            ("Color.primary.opacity(0.72)", Color.primary.opacity(0.72)),
            ("Color.primary.opacity(0.5)", Color.primary.opacity(0.5)),
            ("Color.primary.opacity(0.28)", Color.primary.opacity(0.28)),
            ("Color.primary.opacity(0.06)", Color.primary.opacity(0.06)),
            ("Color.primary.opacity(0.08)", Color.primary.opacity(0.08)),
            ("Color.primary.opacity(0.09)", Color.primary.opacity(0.09)),
            ("Color.primary.opacity(0.05)", Color.primary.opacity(0.05)),
        ]
        for (n, c) in sui { print(measureSwiftUI(n, c, scheme)) }
        print(measureStyle(".separator", .separator, scheme))
        print(measureStyle(".quaternary", .quaternary, scheme))
        print(measureStyle(".tertiary", .tertiary, scheme))
        print(measureStyle(".secondary", .secondary, scheme))
        print(measureStyle(".separator over windowBg", .separator, scheme, over: Color(nsColor: .windowBackgroundColor)))
        print(measureStyle(".quaternary over windowBg", .quaternary, scheme, over: Color(nsColor: .windowBackgroundColor)))
        print(measureStyle("Color.green over windowBg", Color.green, scheme, over: Color(nsColor: .windowBackgroundColor)))
        print(measureStyle("Color.orange over windowBg", Color.orange, scheme, over: Color(nsColor: .windowBackgroundColor)))
        print(measureStyle("Color.gray over windowBg", Color.gray, scheme, over: Color(nsColor: .windowBackgroundColor)))
        print(measureStyle("Color.accentColor", Color.accentColor, scheme))
    }
}

/// Same styles, but drawn by a real NSHostingView (what the panel uses), because ImageRenderer
/// has no AppKit appearance and can differ (e.g. .separator).
@MainActor
func hostedPixels() {
    print("=== NSHostingView (real AppKit drawing, over windowBackgroundColor) ===")
    struct Probe: View {
        var body: some View {
            HStack(spacing: 0) {
                ForEach(0..<9, id: \.self) { i in
                    Group {
                        switch i {
                        case 0: Rectangle().fill(.separator)
                        case 1: Rectangle().fill(.quaternary)
                        case 2: Rectangle().fill(Color.green)
                        case 3: Rectangle().fill(Color.orange)
                        case 4: Rectangle().fill(Color.gray)
                        case 5: Rectangle().fill(Color.primary)
                        case 6: Rectangle().fill(Color.primary.opacity(0.06))
                        case 7: Rectangle().fill(Color.primary.opacity(0.05))
                        default: Rectangle().fill(Color.primary.opacity(0.08))
                        }
                    }.frame(width: 8, height: 8)
                }
            }
            .padding(4)
            .background(Color(nsColor: .windowBackgroundColor))
        }
    }
    let names = [".separator", ".quaternary", "green", "orange", "gray", "primary", "primary.06", "primary.05", "primary.08"]
    for (label, aname, _) in appearances {
        let hosting = NSHostingView(rootView: Probe())
        hosting.appearance = NSAppearance(named: aname)
        hosting.frame = NSRect(x: 0, y: 0, width: 80, height: 16)
        let window = NSWindow(contentRect: hosting.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: aname)
        window.contentView = hosting
        hosting.layoutSubtreeIfNeeded()
        guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else { continue }
        hosting.cacheDisplay(in: hosting.bounds, to: rep)
        print("--- \(label) ---")
        for (i, n) in names.enumerated() {
            // Raw bytes: cacheDisplay draws without colour management, so converting through the
            // rep's (display) colour space would distort the numbers.
            let data = rep.bitmapData!
            let off = 8 * rep.bytesPerRow + (4 + i * 8 + 4) * rep.samplesPerPixel
            let c = NSColor(srgbRed: CGFloat(data[off]) / 255, green: CGFloat(data[off + 1]) / 255,
                            blue: CGFloat(data[off + 2]) / 255, alpha: 1)
            print("  HOST \(n.padding(toLength: 14, withPad: " ", startingAt: 0)) \(fmt(rgba(c)))")
        }
    }
}

MainActor.assumeIsolated { run(); hostedPixels() }

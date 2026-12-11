// The e2e WebKit has no `patrol-symbol` scheme, so the same image is made here (same steps as src-tauri/src/appkit_symbol.rs).
// SF symbols cannot be distributed (Apple's license), so the output is not committed and is made locally (e2e/.cache/).
// Usage: render-symbol <name> <size> <weight> <scale> <out.png>
import AppKit

let args = CommandLine.arguments
guard args.count == 6, let size = Double(args[2]), let scale = Double(args[4]) else {
    FileHandle.standardError.write(Data("usage: render-symbol <name> <size> <weight> <scale> <out.png>\n".utf8))
    exit(2)
}
let weights: [String: NSFont.Weight] = [
    "ultralight": .ultraLight, "thin": .thin, "light": .light, "regular": .regular, "medium": .medium,
    "semibold": .semibold, "bold": .bold, "heavy": .heavy, "black": .black,
]
guard let base = NSImage(systemSymbolName: args[1], accessibilityDescription: nil) else { exit(1) }
let configuration = NSImage.SymbolConfiguration(pointSize: size, weight: weights[args[3]] ?? .regular, scale: .medium)
guard let image = base.withSymbolConfiguration(configuration) else { exit(1) }

let width = Int((image.size.width * scale).rounded(.up))
let height = Int((image.size.height * scale).rounded(.up))
guard width >= 1, height >= 1,
      let rep = NSBitmapImageRep(
          bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8, samplesPerPixel: 4,
          hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
      let context = NSGraphicsContext(bitmapImageRep: rep)
else { exit(1) }
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = context
image.draw(in: NSRect(x: 0, y: 0, width: width, height: height))
context.flushGraphics()
NSGraphicsContext.restoreGraphicsState()
guard let png = rep.representation(using: .png, properties: [:]) else { exit(1) }
try png.write(to: URL(fileURLWithPath: args[5]))

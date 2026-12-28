// Renders artwork to a square PNG with AppKit (macOS 14+ reads SVG natively).
//   swiftc -O scripts/render_svg.swift -o render_svg
//   render_svg <artwork> <out.png> <pixels> [inset fraction]
import AppKit

let args = CommandLine.arguments
guard (4...5).contains(args.count), let px = Int(args[3]), px > 0,
      let inset = Double(args.count >= 5 ? args[4] : "0"), inset.isFinite, inset < 0.5 else {
  FileHandle.standardError.write(Data("usage: render_svg <artwork> <out.png> <pixels> [inset fraction]\n".utf8))
  exit(2)
}
guard let image = NSImage(contentsOfFile: args[1]) else {
  FileHandle.standardError.write("cannot read \(args[1])\n".data(using: .utf8)!)
  exit(1)
}
let rep = NSBitmapImageRep(
  bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
  samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
  bytesPerRow: 0, bitsPerPixel: 0)!
rep.size = NSSize(width: px, height: px)
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSGraphicsContext.current?.imageInterpolation = .high
let padding = CGFloat(px) * inset
image.draw(in: NSRect(origin: .zero, size: rep.size).insetBy(dx: padding, dy: padding))
NSGraphicsContext.restoreGraphicsState()
try rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]))

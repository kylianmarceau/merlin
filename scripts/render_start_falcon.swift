// Cuts the painted falcon out of the Ice Blue tile for the New Tab page and
// splits its brush strokes into three template masks the page tints with the
// space colour (StartFalcon in apps/browser/src/components/start):
//   start-falcon-paint  the whole falcon
//   start-falcon-shade  the darker strokes, laid over it in a deeper shade
//   start-falcon-light  the pale underside, laid over it in a lighter tint
// Stacked, they recolour the painting by its lightness, so any colour keeps
// the brush texture. Without a suffix it also writes start-grain.png, the
// fine paper grain tiled over the page behind the card.
//   swiftc -O scripts/render_start_falcon.swift -o render_start_falcon
//   render_start_falcon <tile.png> <out dir> <width pixels> [file suffix, e.g. @2x]
import AppKit

let args = CommandLine.arguments
guard (4...5).contains(args.count), let outWidth = Int(args[3]), outWidth > 0,
      let tile = NSImage(contentsOfFile: args[1])?.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
  FileHandle.standardError.write(Data("usage: render_start_falcon <tile.png> <out dir> <width pixels> [file suffix]\n".utf8))
  exit(2)
}
let suffix = args.count == 5 ? args[4] : ""
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let premultiplied = CGImageAlphaInfo.premultipliedLast.rawValue
let W = tile.width, H = tile.height
var source = [UInt8](repeating: 0, count: W * H * 4)
CGContext(data: &source, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: space,
          bitmapInfo: premultiplied)!.draw(tile, in: CGRect(x: 0, y: 0, width: W, height: H))

// Key at full size, before any scaling, so the edge stays clean. The cobalt
// paint has far less red than the pale tile (about 205), even on its light
// underside (about 85). Colour at the edge is unmixed from the tile so no
// pale fringe is left around the falcon.
var tileColour = [0.0, 0.0, 0.0], samples = 0.0
for y in 150..<230 { for x in 250..<900 {
  let i = (y * W + x) * 4
  for c in 0..<3 { tileColour[c] += Double(source[i + c]) }
  samples += 1
}}
tileColour = tileColour.map { $0 / samples }
let clearRed = tileColour[0] - 16, solidRed = 105.0
var cut = [UInt8](repeating: 0, count: W * H * 4)
var minX = W, minY = H, maxX = 0, maxY = 0
for y in 0..<H { for x in 0..<W {
  let i = (y * W + x) * 4
  guard source[i + 3] >= 250 else { continue }  // outside the tile's rounded square
  var a = max(0, min(1, (clearRed - Double(source[i])) / (clearRed - solidRed)))
  a = a * a * (3 - 2 * a)
  guard a >= 0.02 else { continue }
  for c in 0..<3 {
    let paint = max(0, min(255, (Double(source[i + c]) - (1 - a) * tileColour[c]) / a))
    cut[i + c] = UInt8((paint * a).rounded())
  }
  cut[i + 3] = UInt8((a * 255).rounded())
  if a > 0.3 { minX = min(minX, x); maxX = max(maxX, x); minY = min(minY, y); maxY = max(maxY, y) }
}}
let pad = 6
minX = max(0, minX - pad); minY = max(0, minY - pad); maxX = min(W - 1, maxX + pad); maxY = min(H - 1, maxY + pad)
let falcon = CGContext(data: &cut, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: space,
                       bitmapInfo: premultiplied)!.makeImage()!
  .cropping(to: CGRect(x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1))!

let w = outWidth, h = Int((Double(falcon.height) * Double(w) / Double(falcon.width)).rounded())
var small = [UInt8](repeating: 0, count: w * h * 4)
let scaled = CGContext(data: &small, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space,
                       bitmapInfo: premultiplied)!
scaled.interpolationQuality = .high
scaled.draw(falcon, in: CGRect(x: 0, y: 0, width: w, height: h))

// The paint's lightness, from its darkest strokes (0) to the underside (1).
// The main cobalt sits at `pivot`: below it a stroke takes the shade, above
// it the light tint. Keep in step with startFalcon() in tokens.ts.
let darkest = 0.06, lightest = 0.52, pivot = 0.22
var layers = [[UInt8]](repeating: [UInt8](repeating: 0, count: w * h * 4), count: 3)
for i in stride(from: 0, to: w * h * 4, by: 4) {
  let a = Double(small[i + 3]) / 255
  guard a > 0 else { continue }
  let rgb = (0..<3).map { Double(small[i + $0]) / 255 / a }
  let lightness = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
  let t = max(0, min(1, (lightness - darkest) / (lightest - darkest)))
  let weights = [1, t < pivot ? 1 - t / pivot : 0, t > pivot ? (t - pivot) / (1 - pivot) : 0]
  for (layer, weight) in weights.enumerated() {
    let value = UInt8((a * weight * 255).rounded())
    // White template pixels, premultiplied: every channel equals alpha.
    for c in 0..<4 { layers[layer][i + c] = value }
  }
}
for (layer, name) in ["paint", "shade", "light"].enumerated() {
  var pixels = layers[layer]
  let image = CGContext(data: &pixels, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space,
                        bitmapInfo: premultiplied)!.makeImage()!
  let rep = NSBitmapImageRep(cgImage: image)
  try rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]).appendingPathComponent("start-falcon-\(name)\(suffix).png"))
}
print("start-falcon\(suffix): \(w)×\(h)")

// A seamless tile of light and dark specks; the page sets how strongly it shows.
if suffix.isEmpty {
  let side = 256
  var grain = [UInt8](repeating: 0, count: side * side * 4)
  var seed: UInt32 = 0x4D45524C  // fixed, so the tile is the same on every run
  for i in stride(from: 0, to: grain.count, by: 4) {
    seed = seed &* 1_664_525 &+ 1_013_904_223
    let alpha = UInt8(seed >> 26) * 4  // 0 to 252
    let light = (seed >> 8) & 1 == 1
    for c in 0..<3 { grain[i + c] = light ? alpha : 0 }
    grain[i + 3] = alpha
  }
  let image = CGContext(data: &grain, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4, space: space,
                        bitmapInfo: premultiplied)!.makeImage()!
  try NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!
    .write(to: URL(fileURLWithPath: args[2]).appendingPathComponent("start-grain.png"))
}

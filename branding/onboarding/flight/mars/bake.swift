// Bakes the intro's Mars landscape: HiRISE stereo for the ground the camera
// stands on, MOLA for the canyon around it.
// Outputs, into <outdir>:
//   MerlinFlight.terrain    header, then LZFSE planes: HiRISE relief (1 m), canyon heights, survey mask
//   MerlinFlight.jpg        the HiRISE photograph at 0.25 m around the camera
//   MerlinFlight.ridge.jpg  the HiRISE photograph at 1 m over the whole survey
//   MerlinFlight.far.jpg    the canyon's colour and light, from the MOLA heights
// Usage: bake <site.json> <download dir> <outdir>
import Foundation
import simd

struct Site: Decodable {
  var dtm: String; var dtmRowOffset: Int
  var crop: [Int]                       // DTM pixels x0 y0 x1 y1
  var far: String; var farOrigin: [Double]; var farScale: Double
  var near: String; var nearOrigin: [Double]; var nearScale: Double
  var mola: String; var molaWindow: [Int]   // row0 col0 width height inside the 128 ppd tile
  var molaTile: [Double]                    // tile's north latitude and west longitude
  var anchor: [Double]                  // the falcon's crest, DTM pixels
  var heading: Double                   // degrees from north toward the view
  var metresPerUnit: Double; var groundY: Double; var exaggeration: Double
  var rings: Int; var spokes: Int; var nearUnits: Double; var farUnits: Double
  var canyonTexels: Int; var canyonMetres: Double
  var reliefSigma: Double               // metres; HiRISE relief is measured against this blur
  var outsideRelief: Double             // survey relief repeated over the canyon floor
  var palette: [[Double]]
  var sunAzimuth: Double; var sunElevation: Double
  var shadowStrength: Double; var occlusionStrength: Double
  var smooth: Int
}

let args = CommandLine.arguments
let site = try JSONDecoder().decode(Site.self, from: Data(contentsOf: URL(fileURLWithPath: args[1])))
let downloads = URL(fileURLWithPath: args[2])
let out = args[3]
func input(_ name: String) -> URL { downloads.appendingPathComponent(name) }
func log(_ s: String) { FileHandle.standardError.write((s + "\n").data(using: .utf8)!) }
let marsRadius = 3396190.0

// MARK: HiRISE heights

func labelValue(_ label: String, _ key: String) -> String? {
  for line in label.components(separatedBy: .newlines) {
    let parts = line.split(separator: "=", maxSplits: 1)
    if parts.count == 2, parts[0].trimmingCharacters(in: .whitespaces) == key {
      return parts[1].trimmingCharacters(in: .whitespacesAndNewlines).components(separatedBy: " ").first
    }
  }
  return nil
}
let dtmData = try Data(contentsOf: input(site.dtm), options: .alwaysMapped)
let label = String(decoding: dtmData.prefix(65536), as: UTF8.self)
let recordBytes = Int(labelValue(label, "RECORD_BYTES")!)!
let imageRecord = Int(labelValue(label, "^IMAGE")!)!
let samples = Int(labelValue(label, "LINE_SAMPLES")!)!
let metresPerTexel = Double(labelValue(label, "MAP_SCALE")!)!
let sampleOffset = Double(labelValue(label, "SAMPLE_PROJECTION_OFFSET")!)!
let lineOffset = Double(labelValue(label, "LINE_PROJECTION_OFFSET")!)!
let centreLongitude = Double(labelValue(label, "CENTER_LONGITUDE")!)!
let projectionLatitude = Double(labelValue(label, "CENTER_LATITUDE")!)!
let x0 = site.crop[0], y0 = site.crop[1], w = site.crop[2] - site.crop[0], h = site.crop[3] - site.crop[1]
var dem = [Float](repeating: .nan, count: w*h)
dtmData.withUnsafeBytes { raw in
  let base = raw.baseAddress!.advanced(by: (imageRecord-1)*recordBytes)
  for j in 0..<h {
    let row = base.advanced(by: (y0 + j - site.dtmRowOffset)*samples*4)
    for i in 0..<w {
      let v = Float(bitPattern: UInt32(littleEndian: row.loadUnaligned(fromByteOffset: (x0+i)*4, as: UInt32.self)))
      if v > -10000 && v < 30000 { dem[j*w+i] = v }
    }
  }
}
let surveyed = dem.map { !$0.isNaN }
var holes = dem.indices.filter { dem[$0].isNaN }
log("DTM \(w)x\(h) at \(metresPerTexel) m, \(holes.count) unsurveyed")
while !holes.isEmpty {
  var next: [Int] = [], updates: [(Int, Float)] = []
  for k in holes {
    let x = k % w, y = k / w; var s: Float = 0, n: Float = 0
    for (dx, dy) in [(-1,0),(1,0),(0,-1),(0,1)] where x+dx >= 0 && x+dx < w && y+dy >= 0 && y+dy < h {
      let v = dem[(y+dy)*w + x+dx]; if !v.isNaN { s += v; n += 1 }
    }
    if n > 0 { updates.append((k, s/n)) } else { next.append(k) }
  }
  for (k, v) in updates { dem[k] = v }
  holes = next
}
for _ in 0..<site.smooth {
  let src = dem
  dem.withUnsafeMutableBufferPointer { o in
    DispatchQueue.concurrentPerform(iterations: h) { j in
      for i in 0..<w {
        var s: Float = 0, n: Float = 0
        for dy in -1...1 { for dx in -1...1 {
          let x = min(w-1, max(0, i+dx)), y = min(h-1, max(0, j+dy))
          let k: Float = (dx == 0 && dy == 0) ? 4 : ((dx == 0 || dy == 0) ? 2 : 1)
          s += src[y*w+x]*k; n += k
        } }
        o[j*w+i] = s/n
      }
    }
  }
}
@inline(__always) func at(_ i: Int, _ j: Int) -> Float { dem[min(h-1, max(0, j))*w + min(w-1, max(0, i))] }
@inline(__always) func bilinear(_ x: Double, _ y: Double) -> Float {
  let i = Int(floor(x)), j = Int(floor(y)), tx = Float(x - floor(x)), ty = Float(y - floor(y))
  return (at(i,j)*(1-tx) + at(i+1,j)*tx)*(1-ty) + (at(i,j+1)*(1-tx) + at(i+1,j+1)*tx)*ty
}

// Map metres: the DTM's own equirectangular frame, east and south of the anchor.
let ax = site.anchor[0], ay = site.anchor[1]                 // DTM pixels
let cosProjection = cos(projectionLatitude * .pi/180)
func dtmToMap(_ s: Double, _ l: Double) -> SIMD2<Double> { SIMD2((s - ax)*metresPerTexel, (l - ay)*metresPerTexel) }
// Longitude/latitude of a DTM pixel (0-based), from the PDS projection.
func dtmLonLat(_ s: Double, _ l: Double) -> SIMD2<Double> {
  let x = (s - sampleOffset)*metresPerTexel, y = (lineOffset - l - 1)*metresPerTexel
  return SIMD2(centreLongitude + x/(marsRadius*cosProjection)*180/Double.pi, y/marsRadius*180/Double.pi)
}
let anchorLonLat = dtmLonLat(ax, ay)
log(String(format: "anchor at %.4f°N %.4f°E", anchorLonLat.y, anchorLonLat.x))

// Survey mask: 1 well inside the surveyed area, fading to 0 at its edge (8 m cells).
let maskCell = 8, mw = w / maskCell, mh = h / maskCell
var mask = [Float](repeating: 0, count: mw*mh)
do {
  var inside = [Bool](repeating: false, count: mw*mh)
  for j in 0..<mh { for i in 0..<mw {
    var all = true
    for dy in 0..<maskCell { for dx in 0..<maskCell where !surveyed[(j*maskCell+dy)*w + i*maskCell+dx] { all = false } }
    inside[j*mw+i] = all && i > 0 && j > 0 && i < mw-1 && j < mh-1
  } }
  // Chamfer distance to the edge, in cells.
  var dist = inside.map { $0 ? Float(1e9) : 0 }
  for j in 0..<mh { for i in 0..<mw where dist[j*mw+i] > 0 {
    var d = dist[j*mw+i]
    if i > 0 { d = min(d, dist[j*mw+i-1] + 1) }; if j > 0 { d = min(d, dist[(j-1)*mw+i] + 1) }
    if i > 0 && j > 0 { d = min(d, dist[(j-1)*mw+i-1] + 1.414) }; if i < mw-1 && j > 0 { d = min(d, dist[(j-1)*mw+i+1] + 1.414) }
    dist[j*mw+i] = d
  } }
  for j in stride(from: mh-1, through: 0, by: -1) { for i in stride(from: mw-1, through: 0, by: -1) where dist[j*mw+i] > 0 {
    var d = dist[j*mw+i]
    if i < mw-1 { d = min(d, dist[j*mw+i+1] + 1) }; if j < mh-1 { d = min(d, dist[(j+1)*mw+i] + 1) }
    if i < mw-1 && j < mh-1 { d = min(d, dist[(j+1)*mw+i+1] + 1.414) }; if i > 0 && j < mh-1 { d = min(d, dist[(j+1)*mw+i-1] + 1.414) }
    dist[j*mw+i] = d
  } }
  let fade = 300.0 / Double(maskCell)
  for k in mask.indices { let t = min(1, Double(dist[k])/fade); mask[k] = Float(t*t*(3 - 2*t)) }
}

// The survey's broad shape, blurred at reliefSigma; HiRISE relief is measured against it.
let coarse = 4, cw = w / coarse, ch = h / coarse
var broad = [Float](repeating: 0, count: cw*ch)
for j in 0..<ch { for i in 0..<cw {
  var s: Float = 0
  for dy in 0..<coarse { for dx in 0..<coarse { s += dem[(j*coarse+dy)*w + i*coarse+dx] } }
  broad[j*cw+i] = s/Float(coarse*coarse)
} }
do {
  let sigma = site.reliefSigma/(metresPerTexel*Double(coarse)), radius = Int(3*sigma)
  let kernel = (-radius...radius).map { Float(exp(-Double($0*$0)/(2*sigma*sigma))) }
  func pass(_ src: [Float], horizontal: Bool) -> [Float] {
    var dst = [Float](repeating: 0, count: cw*ch)
    dst.withUnsafeMutableBufferPointer { o in
      DispatchQueue.concurrentPerform(iterations: ch) { j in
        for i in 0..<cw {
          var s: Float = 0, n: Float = 0
          for (k, wt) in kernel.enumerated() {
            let x = horizontal ? i + k - radius : i, y = horizontal ? j : j + k - radius
            guard x >= 0, y >= 0, x < cw, y < ch else { continue }
            s += src[y*cw+x]*wt; n += wt
          }
          o[j*cw+i] = s/n
        }
      }
    }
    return dst
  }
  broad = pass(pass(broad, horizontal: true), horizontal: false)
}
@inline(__always) func broadAt(_ x: Double, _ y: Double) -> Float {   // crop texels
  let u = x/Double(coarse) - 0.5, v = y/Double(coarse) - 0.5
  let i = Int(floor(u)), j = Int(floor(v)), tx = Float(u - floor(u)), ty = Float(v - floor(v))
  func b(_ a: Int, _ c: Int) -> Float { broad[min(ch-1, max(0, c))*cw + min(cw-1, max(0, a))] }
  return (b(i,j)*(1-tx) + b(i+1,j)*tx)*(1-ty) + (b(i,j+1)*(1-tx) + b(i+1,j+1)*tx)*ty
}
var relief = [Float](repeating: 0, count: w*h)
relief.withUnsafeMutableBufferPointer { o in
  DispatchQueue.concurrentPerform(iterations: h) { j in
    for i in 0..<w { o[j*w+i] = dem[j*w+i] - broadAt(Double(i)+0.5, Double(j)+0.5) }
  }
}

// MARK: Canyon heights from MOLA

let mw0 = site.molaWindow, molaW = mw0[2], molaH = mw0[3]
let molaRaw = try Data(contentsOf: input(site.mola))
precondition(molaRaw.count == molaW*molaH*2, "MOLA window size")
var mola = [Float](repeating: 0, count: molaW*molaH)
molaRaw.withUnsafeBytes { r in
  for k in 0..<molaW*molaH { mola[k] = Float(Int16(bigEndian: r.loadUnaligned(fromByteOffset: k*2, as: Int16.self))) }
}
// Catmull-Rom over MOLA pixels, addressed by longitude/latitude.
func molaAt(_ ll: SIMD2<Double>) -> Float {
  let r = (site.molaTile[0] - ll.y)*128 - 0.5 - Double(mw0[0]), c = (ll.x - site.molaTile[1])*128 - 0.5 - Double(mw0[1])
  let i = Int(floor(c)), j = Int(floor(r)), tx = Float(c - floor(c)), ty = Float(r - floor(r))
  func p(_ a: Int, _ b: Int) -> Float { mola[min(molaH-1, max(0, b))*molaW + min(molaW-1, max(0, a))] }
  func cr(_ a: Float, _ b: Float, _ c: Float, _ d: Float, _ t: Float) -> Float {
    b + 0.5*t*(c - a + t*(2*a - 5*b + 4*c - d + t*(3*(b - c) + d - a)))
  }
  var rows = [Float]()
  for dy in -1...2 { rows.append(cr(p(i-1,j+dy), p(i,j+dy), p(i+1,j+dy), p(i+2,j+dy), tx)) }
  return cr(rows[0], rows[1], rows[2], rows[3], ty)
}
// Offset between the survey's datum and MOLA, from the well-surveyed interior.
var offsetSum = 0.0, offsetCount = 0.0
for j in stride(from: 0, to: h, by: 40) { for i in stride(from: 0, to: w, by: 40) where mask[min(mh-1, j/maskCell)*mw + min(mw-1, i/maskCell)] > 0.99 {
  offsetSum += Double(molaAt(dtmLonLat(Double(x0+i), Double(y0+j))) - broadAt(Double(i), Double(j))); offsetCount += 1
} }
let datum = Float(offsetSum/offsetCount)
log(String(format: "MOLA sits %.1f m from the survey", datum))

let N = site.canyonTexels, step = site.canyonMetres
// The canyon grid is centred on the anchor, axis-aligned east/south.
var canyon = [Float](repeating: 0, count: N*N)
canyon.withUnsafeMutableBufferPointer { o in
  DispatchQueue.concurrentPerform(iterations: N) { j in
    for i in 0..<N {
      let m = SIMD2((Double(i) + 0.5 - Double(N)/2)*step, (Double(j) + 0.5 - Double(N)/2)*step)   // east, south
      // Back to longitude/latitude through the DTM frame.
      let s = ax + m.x/metresPerTexel, l = ay + m.y/metresPerTexel
      var v = molaAt(dtmLonLat(s, l))
      let ci = s - Double(x0), cj = l - Double(y0)
      if ci >= 0, cj >= 0, ci < Double(w), cj < Double(h) {
        let k = mask[min(mh-1, Int(cj)/maskCell)*mw + min(mw-1, Int(ci)/maskCell)]
        v = v*(1-k) + (broadAt(ci, cj) + datum)*k
      }
      o[j*N+i] = v
    }
  }
}
// Smooth the seam where the blurred survey meets MOLA.
for _ in 0..<2 {
  let src = canyon
  canyon.withUnsafeMutableBufferPointer { o in
    DispatchQueue.concurrentPerform(iterations: N) { j in
      for i in 0..<N {
        var s: Float = 0, n: Float = 0
        for dy in -1...1 { for dx in -1...1 {
          let x = min(N-1, max(0, i+dx)), y = min(N-1, max(0, j+dy)); let k: Float = (dx == 0 && dy == 0) ? 4 : ((dx == 0 || dy == 0) ? 2 : 1)
          s += src[y*N+x]*k; n += k
        } }
        o[j*N+i] = s/n
      }
    }
  }
}

// MARK: Light, from the measured sun

let az = site.sunAzimuth * .pi/180, el = site.sunElevation * .pi/180
let sunMap = SIMD2(sin(az), -cos(az))     // east, south
let sun3 = SIMD3(sin(az)*cos(el), -cos(az)*cos(el), sin(el))   // east, south, up
let ex = Float(site.exaggeration)
func shade(height: (Double, Double) -> Float, at i: Double, _ j: Double, cell: Double, reach: Double, occlusionRadii: [Double]) -> Float {
  let h0 = height(i, j)*ex
  let rise = Float(tan(el)*cell)
  var lit: Float = 1, t = 1.0
  while t*cell < reach {
    let above = h0 + Float(t)*rise - height(i + sunMap.x*t, j + sunMap.y*t)*ex
    lit = min(lit, 9*above/Float(t*cell))
    if lit <= -0.2 { break }
    t += max(1, t*0.06)
  }
  lit = max(0, min(1, lit))
  var occ: Float = 0
  for k in 0..<8 {
    let a = Double(k)*Double.pi/4 + 0.2
    var horizon: Float = 0
    for r in occlusionRadii {
      horizon = max(horizon, (height(i + cos(a)*r, j + sin(a)*r) - height(i, j))*ex/Float(r*cell))
    }
    occ += horizon/sqrt(1 + horizon*horizon)
  }
  let ao = max(0, 1 - occ/8*1.3)
  return (1 - Float(site.shadowStrength)*(1-lit)) * (1 - Float(site.occlusionStrength)*(1-ao))
}
var light = [Float](repeating: 1, count: w*h)
light.withUnsafeMutableBufferPointer { o in
  DispatchQueue.concurrentPerform(iterations: h) { j in
    for i in 0..<w {
      o[j*w+i] = shade(height: { bilinear($0, $1) }, at: Double(i), Double(j), cell: metresPerTexel, reach: 900, occlusionRadii: [3, 8, 20, 45, 90])
    }
  }
}

// MARK: Colour

struct Photo { let w: Int, h: Int; let px: [UInt8] }
func loadPGM(_ url: URL) throws -> Photo {
  let d = try Data(contentsOf: url)
  var c = 0
  func token() -> String {
    while true {
      while c < d.count, [0x20, 0x0a, 0x0d, 0x09].contains(d[c]) { c += 1 }
      guard d[c] == 0x23 else { break }
      while c < d.count, d[c] != 0x0a { c += 1 }
    }
    var t = ""; while c < d.count, ![0x20, 0x0a, 0x0d, 0x09].contains(d[c]) { t.append(Character(UnicodeScalar(d[c]))); c += 1 }
    return t
  }
  precondition(token() == "P5")
  let pw = Int(token())!, ph = Int(token())!; _ = token(); c += 1
  return Photo(w: pw, h: ph, px: [UInt8](d[c..<c+pw*ph]))
}
let farPhoto = try loadPGM(input(site.far)), nearPhoto = try loadPGM(input(site.near))
var histogram = [Int](repeating: 0, count: 256)
for v in stride(from: 0, to: farPhoto.px.count, by: 7) where farPhoto.px[v] > 0 { histogram[Int(farPhoto.px[v])] += 1 }
let total = histogram.reduce(0, +)
func percentile(_ q: Double) -> Double {
  var acc = 0; for (i, c) in histogram.enumerated() { acc += c; if Double(acc) >= q*Double(total) { return Double(i) } }; return 255
}
let lo = percentile(0.003), hi = percentile(0.998), median = percentile(0.5)
log("photo range \(lo)…\(hi), median \(median)")
func grade(_ l: Double) -> SIMD3<Double> {
  let x = min(1, max(0, l))
  let s = site.palette
  for k in 1..<s.count where x <= s[k][0] {
    let t = (x - s[k-1][0])/(s[k][0] - s[k-1][0])
    return SIMD3(s[k-1][1], s[k-1][2], s[k-1][3]) + (SIMD3(s[k][1], s[k][2], s[k][3]) - SIMD3(s[k-1][1], s[k-1][2], s[k-1][3]))*t
  }
  return SIMD3(s.last![1], s.last![2], s.last![3])
}
@inline(__always) func lightAt(_ x: Double, _ y: Double) -> Float {
  let i = Int(floor(x)), j = Int(floor(y)), tx = Float(x - floor(x)), ty = Float(y - floor(y))
  func l(_ a: Int, _ b: Int) -> Float { light[min(h-1, max(0, b))*w + min(w-1, max(0, a))] }
  return (l(i,j)*(1-tx) + l(i+1,j)*tx)*(1-ty) + (l(i,j+1)*(1-tx) + l(i+1,j+1)*tx)*ty
}
func colourMap(_ p: Photo, origin: [Double], photoScale: Double, u0: Double, v0: Double, u1: Double, v1: Double, scale: Double) -> ([UInt8], Int, Int) {
  let ow = Int((u1-u0)*scale), oh = Int((v1-v0)*scale)
  var rgb = [UInt8](repeating: 0, count: ow*oh*3)
  let box = max(1, Int((photoScale/scale).rounded()))
  rgb.withUnsafeMutableBufferPointer { o in
    DispatchQueue.concurrentPerform(iterations: oh) { j in
      for i in 0..<ow {
        let cu = u0 + (Double(i)+0.5)/scale, cv = v0 + (Double(j)+0.5)/scale
        let px = (Double(x0) + cu - origin[0])*photoScale, py = (Double(y0) + cv - origin[1])*photoScale
        var s = 0.0, c = 0.0
        for dy in 0..<box { for dx in 0..<box {
          let xi = Int(px) - box/2 + dx, yi = Int(py) - box/2 + dy
          if xi >= 0, yi >= 0, xi < p.w, yi < p.h { let v = p.px[yi*p.w + xi]; if v > 0 { s += Double(v); c += 1 } }
        } }
        let l = c > 0 ? (s/c - lo)/(hi - lo) : (median - lo)/(hi - lo)
        let col = grade(l) * Double(lightAt(cu - 0.5, cv - 0.5))
        for k in 0..<3 { o[(j*ow+i)*3+k] = UInt8(max(0, min(255, col[k]*255 + 0.5))) }
      }
    }
  }
  return (rgb, ow, oh)
}
func writeJPEG(_ px: [UInt8], _ w: Int, _ h: Int, _ path: String, quality: Int) throws {
  var data = Data("P6\n\(w) \(h)\n255\n".utf8); data.append(contentsOf: px)
  let p = Process(); p.executableURL = URL(fileURLWithPath: "/opt/homebrew/bin/ffmpeg")
  p.arguments = ["-nostdin", "-loglevel", "error", "-y", "-f", "image2pipe", "-vcodec", "ppm", "-i", "-",
                 "-frames:v", "1", "-q:v", "\(quality)", "-pix_fmt", "yuvj420p", path]
  let pipe = Pipe(); p.standardInput = pipe; try p.run()
  pipe.fileHandleForWriting.write(data); try pipe.fileHandleForWriting.close(); p.waitUntilExit()
}
let (farRGB, fw, fh) = colourMap(farPhoto, origin: site.farOrigin, photoScale: site.farScale, u0: 0, v0: 0, u1: Double(w), v1: Double(h), scale: 1)
try writeJPEG(farRGB, fw, fh, out + "/MerlinFlight.ridge.jpg", quality: 3)
let nu0 = site.nearOrigin[0] - Double(x0), nv0 = site.nearOrigin[1] - Double(y0)
let nu1 = nu0 + Double(nearPhoto.w)/site.nearScale, nv1 = nv0 + Double(nearPhoto.h)/site.nearScale
let (nearRGB, nw, nh) = colourMap(nearPhoto, origin: site.nearOrigin, photoScale: site.nearScale, u0: nu0, v0: nv0, u1: nu1, v1: nv1, scale: site.nearScale)
try writeJPEG(nearRGB, nw, nh, out + "/MerlinFlight.jpg", quality: 3)
log("photographs \(fw)x\(fh) and \(nw)x\(nh)")

// The canyon beyond the survey: the survey's median colour, lit by the same sun
// over MOLA relief, so the two meet without a seam.
let flatColour = grade((median - lo)/(hi - lo))
var canyonRGB = [UInt8](repeating: 0, count: N*N*3)
@inline(__always) func canyonAt(_ x: Double, _ y: Double) -> Float {
  let i = Int(floor(x)), j = Int(floor(y)), tx = Float(x - floor(x)), ty = Float(y - floor(y))
  func c(_ a: Int, _ b: Int) -> Float { canyon[min(N-1, max(0, b))*N + min(N-1, max(0, a))] }
  return (c(i,j)*(1-tx) + c(i+1,j)*tx)*(1-ty) + (c(i,j+1)*(1-tx) + c(i+1,j+1)*tx)*ty
}
let flatLambert = sun3.z
canyonRGB.withUnsafeMutableBufferPointer { o in
  DispatchQueue.concurrentPerform(iterations: N) { j in
    for i in 0..<N {
      let gx = Double(canyonAt(Double(i)+1, Double(j)) - canyonAt(Double(i)-1, Double(j)))/(2*step)*Double(ex)
      let gy = Double(canyonAt(Double(i), Double(j)+1) - canyonAt(Double(i), Double(j)-1))/(2*step)*Double(ex)
      let n = simd_normalize(SIMD3(-gx, -gy, 1))
      let lambert = max(0, simd_dot(n, sun3))
      let slope = sqrt(gx*gx + gy*gy)
      let lit = Double(shade(height: { canyonAt($0, $1) }, at: Double(i), Double(j), cell: step, reach: 30000, occlusionRadii: [2, 5, 12, 30]))
      // Walls show darker layered rock; flats and crests carry bright dust.
      let rock = min(1, max(0, (slope - 0.25)/0.6))
      var albedo = flatColour*(1 - 0.38*rock) + SIMD3(0.05, 0.02, 0.0)*rock
      albedo *= 0.55 + 0.45*(lambert/flatLambert)
      let col = albedo*lit
      for k in 0..<3 { o[(j*N+i)*3+k] = UInt8(max(0, min(255, col[k]*255 + 0.5))) }
    }
  }
}
try writeJPEG(canyonRGB, N, N, out + "/MerlinFlight.far.jpg", quality: 3)

// MARK: Terrain file

func pack16(_ values: [Float], _ minV: Float, _ quantum: Float) -> [UInt16] {
  values.map { UInt16(max(0, min(65535, (($0 - minV)/quantum).rounded()))) }
}
func planes(_ q: [UInt16], _ width: Int, _ height: Int) throws -> Data {
  var p = [UInt8](repeating: 0, count: width*height*2)
  for j in 0..<height { for i in 0..<width {
    let k = j*width+i
    let left = i > 0 ? Int32(q[k-1]) : (j > 0 ? Int32(q[k-width]) : 0)
    let up = j > 0 ? Int32(q[k-width]) : left
    let corner = (i > 0 && j > 0) ? Int32(q[k-width-1]) : up
    let r = UInt16(bitPattern: Int16(truncatingIfNeeded: Int32(q[k]) - (left + up - corner)))
    p[k] = UInt8(r >> 8); p[width*height + k] = UInt8(r & 0xff)
  } }
  return try (Data(p) as NSData).compressed(using: .lzfse) as Data
}
let reliefQuantum: Float = 0.02, canyonQuantum: Float = 0.2
let reliefMin = relief.min()!, canyonMin = canyon.min()!
log(String(format: "relief %.1f…%.1f m, canyon %.0f…%.0f m", reliefMin, relief.max()!, canyonMin, canyon.max()!))
let reliefPacked = try planes(pack16(relief, reliefMin, reliefQuantum), w, h)
let canyonPacked = try planes(pack16(canyon, canyonMin, canyonQuantum), N, N)
let maskBytes = try (Data(mask.map { UInt8(max(0, min(255, ($0*255).rounded()))) }) as NSData).compressed(using: .lzfse) as Data

// The largest survey rectangle without gaps, for repeating its relief.
var valid = (x0: 0.0, y0: 0.0, x1: Double(w), y1: Double(h))
do {
  // Largest rectangle under a histogram of fully surveyed runs, row by row.
  var best = 0, column = [Int](repeating: 0, count: mw)
  for j in 0..<mh {
    for i in 0..<mw { column[i] = mask[j*mw+i] > 0.999 ? column[i] + 1 : 0 }
    var stack: [Int] = []
    for i in 0...mw {
      let height = i < mw ? column[i] : 0
      while let top = stack.last, column[top] >= height {
        stack.removeLast()
        let left = (stack.last ?? -1) + 1, area = column[top]*(i - left)
        if area > best {
          best = area
          valid = (Double(left*maskCell), Double((j - column[top] + 1)*maskCell), Double(i*maskCell), Double((j+1)*maskCell))
        }
      }
      stack.append(i)
    }
  }
}
let heading = site.heading * .pi/180
let crop = SIMD2(ax - Double(x0) + 0.5, ay - Double(y0) + 0.5)   // texel centres sit at i + 0.5
let info: [Float] = [
  // frame: view heading, metres per world unit, exaggeration, curvature
  Float(cos(heading)), Float(sin(heading)), Float(site.metresPerUnit), Float(site.exaggeration),
  // ground: world height of the anchor, 1/(2R), outside relief, 0
  Float(site.groundY), Float(1/(2*marsRadius)), Float(site.outsideRelief), 0,
  // relief: anchor texel, texels per metre, 1/w
  Float(crop.x), Float(crop.y), Float(1/metresPerTexel), 1/Float(w),
  // reliefRange: min, quantum*65535, 1/h, mask cell in texels
  reliefMin, reliefQuantum*65535, 1/Float(h), Float(maskCell),
  // valid survey rectangle (texels)
  Float(valid.x0), Float(valid.y0), Float(valid.x1), Float(valid.y1),
  // canyon: anchor texel, texels per metre, 1/N
  Float(Double(N)/2), Float(Double(N)/2), Float(1/step), 1/Float(N),
  // canyonRange: min, quantum*65535, datum, 0
  canyonMin, canyonQuantum*65535, datum, 0,
  // detail photograph rectangle (texels)
  Float(nu0), Float(nv0), Float(nu1), Float(nv1),
  // grid: rings, spokes, near and far (world units)
  Float(site.rings), Float(site.spokes), Float(site.nearUnits), Float(site.farUnits),
  // sun in map space: east, south, up
  Float(sun3.x), Float(sun3.y), Float(sun3.z), 0,
]
var file = Data("MRS2".utf8)
var dims: [UInt32] = [UInt32(w), UInt32(h), UInt32(N), UInt32(mw), UInt32(mh), UInt32(info.count),
                      UInt32(reliefPacked.count), UInt32(canyonPacked.count), UInt32(maskBytes.count)]
file.append(Data(bytes: &dims, count: dims.count*4))
var infoCopy = info
file.append(Data(bytes: &infoCopy, count: info.count*4))
file.append(reliefPacked); file.append(canyonPacked); file.append(maskBytes)
try file.write(to: URL(fileURLWithPath: out + "/MerlinFlight.terrain"))
log(String(format: "terrain %.1f MB; valid survey rect %.0f,%.0f–%.0f,%.0f", Double(file.count)/1e6, valid.x0, valid.y0, valid.x1, valid.y1))

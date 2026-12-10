import AppKit
import ExpoModulesCore
import MetalKit

struct MerlinTerrainStop: Record {
  @Field var y: Double = 0
  @Field var station: Double = 0
}

/// Only the two pages straddling the viewport are rasterized. At rest AppKit
/// draws the actual controls, including focus rings, editors and selections.
final class MerlinJourneyPage: ExpoView {
  var station = 0
  weak var journey: MerlinSnowJourney?

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    journey?.pages.remove(self)
    journey = nil
    guard window != nil else { return }
    var ancestor = superview
    while let view = ancestor {
      if let host = view as? MerlinSnowJourney {
        journey = host
        host.pages.add(self)
        break
      }
      ancestor = view.superview
    }
  }

  func image(height: CGFloat, trailing: Bool, device: MTLDevice) -> MTLTexture? {
    let h = min(height, bounds.height)
    guard h > 1, bounds.width > 1 else { return nil }
    let y = isFlipped == trailing ? bounds.maxY - h : bounds.minY
    let region = CGRect(x: bounds.minX, y: y, width: bounds.width, height: h)
    guard let bitmap = bitmapImageRepForCachingDisplay(in: region) else { return nil }
    cacheDisplay(in: region, to: bitmap)
    guard let image = bitmap.cgImage else { return nil }
    return try? MTKTextureLoader(device: device).newTexture(cgImage: image,
      options: [.SRGB: false, .origin: MTKTextureLoader.Origin.topLeft])
  }
}

final class MerlinSnowJourney: ExpoView, FlightOpeningCapture {
  fileprivate let pages = NSHashTable<MerlinJourneyPage>.weakObjects()
  var stops: [MerlinTerrainStop] = [] { didSet { bindScroll(); update() } }
  var still = false { didSet { update() } }
  @objc private(set) var travelStation: Double = 0
  private weak var clip: NSClipView?
  private var observer: NSObjectProtocol?
  private lazy var renderer: PageDissolve? = {
    guard let device = MTLCreateSystemDefaultDevice(),
          let shader = Bundle.main.url(forResource: "PageDissolve", withExtension: "msl") else { return nil }
    return try? PageDissolve(device: device, shader: shader)
  }()
  private let glass = CAMetalLayer()
  private var captures = [Int: MTLTexture]()
  weak var openingCanvas: FlightCanvas? { didSet { restingOpening = nil } }
  private var restingOpening: MTLTexture?
  private var opening: MTLTexture?
  private var openingPending = false
  private var segment: (from: Int, to: Int, progress: Double)?
  private var drawPending = false

  required init(appContext: AppContext? = nil) {
    super.init(appContext: appContext)
    wantsLayer = true
    glass.isHidden = true
    glass.zPosition = 100
    glass.pixelFormat = .bgra8Unorm
    glass.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
    glass.actions = ["hidden": NSNull(), "bounds": NSNull(), "position": NSNull()]
    layer?.addSublayer(glass)
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    if window != nil { bindScroll() } else { unbind(); clear() }
  }
  override func didAddSubview(_ subview: NSView) {
    super.didAddSubview(subview)
    DispatchQueue.main.async { [weak self] in self?.bindScroll() }
  }
  override func layout() {
    super.layout()
    if glass.frame != bounds {
      glass.frame = bounds
      captures.removeAll()
      opening = nil
      restingOpening = nil
    }
    bindScroll()
    update()
  }

  private func bindScroll() {
    guard window != nil, clip == nil else { return }
    func firstScroll(_ root: NSView) -> NSScrollView? {
      if let scroll = root as? NSScrollView { return scroll }
      for child in root.subviews {
        if let scroll = firstScroll(child) { return scroll }
      }
      return nil
    }
    guard let content = firstScroll(self)?.contentView else { return }
    clip = content
    content.postsBoundsChangedNotifications = true
    observer = NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification,
      object: content, queue: .main) { [weak self] _ in self?.update() }
    update()
  }
  private func unbind() {
    if let observer { NotificationCenter.default.removeObserver(observer) }
    observer = nil
    clip = nil
  }
  deinit { unbind() }

  private func clear() {
    segment = nil
    glass.isHidden = true
    captures.removeAll()
    opening = nil
  }

  private func update() {
    guard let clip, let first = stops.first else { clear(); return }
    let y = clip.documentVisibleRect.minY, height = clip.bounds.height
    travelStation = first.station
    for (a, b) in zip(stops, stops.dropFirst()) where b.y > a.y {
      let start = max(a.y, b.y - height)
      let progress = max(0, min(1, (y - start) / max(1, b.y - start)))
      travelStation = a.station + (b.station - a.station) * progress
      if y >= b.y { continue }
      if !still && progress > 0.002 && progress < 0.998 {
        let from = Int(a.station), to = Int(b.station)
        if segment?.from != from || segment?.to != to {
          captures.removeAll()
          if from != 0 { opening = nil }
        }
        segment = (from, to, progress)
        if from == 0 && opening == nil && restingOpening == nil && !openingPending { openingCanvas?.requestFrame() }
        scheduleDraw()
        return
      }
      break
    }
    clear()
  }

  /// Read the actual falcon frame on the film's queue before it is presented.
  /// Ignore a completed capture if the user has already scrolled back to rest.
  func captureOpening(_ source: MTLTexture, in command: MTLCommandBuffer, resting: Bool) {
    if !resting { restingOpening = nil }
    guard !openingPending, resting || (segment?.from == 0 && opening == nil) else { return }
    let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: source.pixelFormat,
      width: source.width, height: source.height, mipmapped: false)
    desc.storageMode = .private
    desc.usage = .shaderRead
    guard let copy = source.device.makeTexture(descriptor: desc), let blit = command.makeBlitCommandEncoder() else { return }
    openingPending = true
    blit.copy(from: source, to: copy)
    blit.endEncoding()
    command.addCompletedHandler { [weak self] result in
      DispatchQueue.main.async {
        guard let self else { return }
        self.openingPending = false
        guard result.status == .completed else { return }
        if resting { self.restingOpening = copy }
        if self.segment?.from == 0 {
          self.opening = copy
          self.scheduleDraw()
        }
      }
    }
  }

  private func scheduleDraw() {
    guard !drawPending else { return }
    drawPending = true
    DispatchQueue.main.async { [weak self] in
      guard let self else { return }
      self.drawPending = false
      self.draw()
    }
  }

  private func draw() {
    guard let segment, let window, window.occlusionState.contains(.visible),
          !isHiddenOrHasHiddenAncestor, bounds.width > 1, bounds.height > 1, let renderer else { return }
    func texture(_ station: Int, trailing: Bool) -> MTLTexture? {
      if station == 0 { return opening ?? restingOpening }
      if let saved = captures[station] { return saved }
      let page = pages.allObjects.first { $0.station == station }
      let image = page?.image(height: bounds.height, trailing: trailing, device: renderer.device)
      captures[station] = image
      return image
    }
    guard let from = texture(segment.from, trailing: true), let to = texture(segment.to, trailing: false) else {
      glass.isHidden = true
      return
    }
    let scale = min(window.backingScaleFactor, 1.5)
    let size = CGSize(width: (bounds.width*scale).rounded(), height: (bounds.height*scale).rounded())
    if glass.device == nil { glass.device = renderer.device }
    if glass.drawableSize != size { glass.drawableSize = size }
    guard let drawable = glass.nextDrawable(), let command = renderer.queue.makeCommandBuffer() else { return }
    renderer.draw(command, target: drawable.texture, from: from, to: to, progress: Float(segment.progress))
    command.present(drawable)
    command.commit()
    glass.isHidden = false
  }
}

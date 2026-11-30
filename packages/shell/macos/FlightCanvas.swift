import AppKit
import MetalKit
import simd

/// Dragging holds the cut while the real-time particle clock keeps running.
final class FlightCanvas: MTKView, MTKViewDelegate {
  var onHold: ((Bool) -> Void)?
  weak var journey: MerlinSnowJourney?
  let renderer: FlightRenderer
  private let origin = CACurrentMediaTime()
  var particleTime: CFTimeInterval { CACurrentMediaTime() - origin }
  private var previousFrame = CACurrentMediaTime()
  private var holdStart: CFTimeInterval?
  private var heldDuration = 0.0
  private var tracking: NSTrackingArea?
  private var pointer: SIMD2<Float>?
  private var orbit = SIMD2<Float>.zero
  private var hover = SIMD2<Float>.zero
  private var pose = SIMD4<Float>.zero
  private var dragStart = SIMD2<Float>.zero
  private var changedForm = false
  private var form: Float = 0
  private var strokes: [FlightStroke] = []

  init(device: MTLDevice, renderer: FlightRenderer) {
    self.renderer = renderer
    super.init(frame: .zero, device: device)
    depthStencilPixelFormat = .depth32Float
    framebufferOnly = false
    colorPixelFormat = .bgra8Unorm
    preferredFramesPerSecond = 60
    delegate = self
  }
  required init(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
  override var mouseDownCanMoveWindow: Bool { false }

  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    if let tracking { removeTrackingArea(tracking) }
    let area = NSTrackingArea(rect: .zero, options: [.activeInKeyWindow, .inVisibleRect, .mouseEnteredAndExited, .mouseMoved],
                              owner: self, userInfo: nil)
    addTrackingArea(area)
    tracking = area
  }

  override func resetCursorRects() {
    super.resetCursorRects()
    addCursorRect(visibleRect, cursor: holdStart == nil ? .openHand : .closedHand)
  }

  private func sample(_ event: NSEvent) {
    guard bounds.height > 0, bounds.width > 0 else { return }
    let location = convert(event.locationInWindow, from: nil)
    let pos = SIMD2(Float((2*location.x-bounds.width)/bounds.height),
                    Float((2*location.y/bounds.height-1)*(isFlipped ? -1 : 1)))
    hover = simd_clamp(pos, SIMD2(repeating: -1), SIMD2(repeating: 1))
    defer { pointer = pos }
    guard let last = pointer else { return }
    let delta = pos-last
    guard simd_length_squared(delta) > 0.0000001 else { return }
    let held = holdStart != nil
    if held {
      let travel = pos - dragStart
      if !changedForm, abs(travel.x) > 0.86 * FlightRenderer.sculptureScale, abs(travel.x) > abs(travel.y) * 1.3 {
        form = 1 - form
        changedForm = true
      }
      orbit.x = min(1.1, max(-1.1, orbit.x + delta.x*0.22))
      orbit.y = min(0.48, max(-0.48, orbit.y-delta.y*0.18))
    }
    let power: Float = held ? 1.2 : 0.93
    let radius: Float = (held ? 0.22 : 0.16) * FlightRenderer.sculptureScale
    let impulse = SIMD4(delta.x,delta.y,power,radius)
    // Retain curved paths between draws. Coalesce only if input outruns the GPU.
    if strokes.count == 32 {
      strokes[31].segment.z = pos.x
      strokes[31].segment.w = pos.y
      strokes[31].impulse.x += delta.x
      strokes[31].impulse.y += delta.y
    } else {
      strokes.append(FlightStroke(segment: SIMD4(last.x,last.y,pos.x,pos.y), impulse: impulse))
    }
  }

  override func mouseEntered(with event: NSEvent) { pointer = nil; sample(event) }
  override func mouseMoved(with event: NSEvent) { sample(event) }
  override func mouseExited(with event: NSEvent) {
    if holdStart == nil { pointer = nil; hover = .zero }
  }

  override func mouseDown(with event: NSEvent) {
    guard holdStart == nil else { return }
    pointer = nil
    sample(event)
    dragStart = pointer ?? .zero
    changedForm = false
    holdStart = CACurrentMediaTime()
    window?.invalidateCursorRects(for: self)
    onHold?(true)
  }
  override func mouseDragged(with event: NSEvent) { sample(event) }
  override func mouseUp(with event: NSEvent) { releaseHold() }

  func releaseHold() {
    guard let start = holdStart else { return }
    heldDuration += CACurrentMediaTime()-start
    holdStart = nil
    pointer = nil
    hover = .zero
    window?.invalidateCursorRects(for: self)
    onHold?(false)
  }

  func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
  func draw(in view: MTKView) {
    guard let pass = currentRenderPassDescriptor, let surface = currentDrawable,
          let command = renderer.queue.makeCommandBuffer() else { return }
    let now = CACurrentMediaTime()
    let dt = Float(min(0.1,now-previousFrame))
    previousFrame = now
    if holdStart == nil { orbit *= exp(-dt*1.35) }
    let target = SIMD4(orbit.x,orbit.y,hover.x,hover.y)
    pose += (target-pose)*(1-exp(-dt*11))
    let elapsed = min(FlightRenderer.duration, (holdStart ?? now)-origin-heldDuration)
    let frame = FlightFrame(viewport: SIMD4(Float(drawableSize.width), Float(drawableSize.height),
                                             Float(elapsed), Float(now-origin)), pose: pose, form: form)
    renderer.encode(command, pass: pass, frame: frame, strokes: strokes)
    strokes.removeAll(keepingCapacity: true)
    journey?.captureOpening(surface.texture, in: command)
    command.present(surface)
    command.commit()
  }
}

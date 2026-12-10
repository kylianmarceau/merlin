import AppKit
import AVFoundation
import MetalKit

/// Where the film hands its frames for the journey's dissolve: the React
/// shell's MerlinSnowJourney. The GPUI shell has none.
protocol FlightOpeningCapture: AnyObject {
  var openingCanvas: FlightCanvas? { get set }
  func captureOpening(_ source: MTLTexture, in command: MTLCommandBuffer, resting: Bool)
}

/// The first-run film: the falcon's flight in Metal (an AVPlayer movie
/// where Metal can't run), its score, and the keys that move on from it.
/// The React shell's MerlinWelcomeFilm and the GPUI shell both host it.
final class WelcomeFilmView: NSView {
  var onFinished: (() -> Void)?
  var onContinue: (() -> Void)?
  var onToggleMute: (() -> Void)?
  /// Takes the wheel when the host's scroll view isn't an ancestor (GPUI's
  /// window keeps its native views beside its own); nil passes it up.
  var onScroll: ((NSEvent) -> Void)?
  var inView = true {
    didSet { if inView != oldValue { updateVisibility() } }
  }
  var soundEnabled = false {
    didSet { player?.isMuted = !soundEnabled }
  }

  private var canvas: FlightCanvas?
  private var player: AVPlayer?
  private var scoreReady: NSKeyValueObservation?
  private var scorePrimed = false
  private var picture: AVPlayerLayer?
  private var keyMonitor: Any?
  private var observers: [NSObjectProtocol] = []
  private var preparation: UUID?
  private var deadline: DispatchWorkItem?
  private var due = 0.0
  private var remaining = FlightRenderer.duration
  private var finished = false

  override func scrollWheel(with event: NSEvent) {
    if let onScroll { onScroll(event) } else { super.scrollWheel(with: event) }
  }

  override func layout() {
    super.layout()
    canvas?.frame = bounds
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    picture?.frame = bounds
    CATransaction.commit()
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    guard let window else { stop(); return }
    guard keyMonitor == nil else { return }
    wantsLayer = true
    layer?.masksToBounds = true
    observers.append(NotificationCenter.default.addObserver(forName: NSWindow.didResignKeyNotification,
      object: window, queue: .main) { [weak self] _ in self?.canvas?.releaseHold() })
    observers.append(NotificationCenter.default.addObserver(forName: NSWindow.didChangeOcclusionStateNotification,
      object: window, queue: .main) { [weak self] _ in self?.updateVisibility() })
    keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
      guard let self, self.inView, let window = self.window, window === (event.window ?? NSApp.keyWindow),
            event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty else { return event }
      if [53, 49, 125, 121].contains(event.keyCode) {
        if !event.isARepeat { self.finish(); self.onContinue?() }
        return nil
      }
      if event.charactersIgnoringModifiers?.lowercased() == "m" {
        if !event.isARepeat { self.onToggleMute?() }
        return nil
      }
      return event
    }
    prepareRenderer()
  }

  // Compiling the shader pipelines and baking the terrain can take several
  // seconds. The poster, scroll view and keyboard stay usable in the meantime.
  private func prepareRenderer() {
    guard preparation == nil else { return }
    let token = UUID()
    preparation = token
    let resources = Bundle.main.resourceURL
    DispatchQueue.global(qos: .userInitiated).async { [weak self] in
      let device = MTLCreateSystemDefaultDevice()
      let renderer = autoreleasepool {
        device.flatMap { gpu in resources.flatMap { try? FlightRenderer(device: gpu, resources: $0) } }
      }
      DispatchQueue.main.async { [weak self] in
        guard let self, self.preparation == token, self.window != nil else { return }
        self.preparation = nil
        if let renderer, let device {
          if let canvas = self.canvas { canvas.install(renderer); return }
          let view = FlightCanvas(device: device, renderer: renderer)
          var ancestor = self.superview
          while ancestor != nil && !(ancestor is FlightOpeningCapture) { ancestor = ancestor?.superview }
          view.journey = ancestor as? FlightOpeningCapture
          view.journey?.openingCanvas = view
          view.frame = self.bounds
          view.onHold = { [weak self] held in self?.hold(held) }
          view.onRendererNeeded = { [weak self] in self?.prepareRenderer() }
          self.canvas = view
          self.addSubview(view)
          if self.finished { view.finish() }
          else { self.prepareScore() }
        } else {
          self.canvas?.removeFromSuperview()
          self.canvas = nil
          guard let url = Bundle.main.url(forResource: "MerlinFlight", withExtension: "mp4") else {
            self.finish()
            return
          }
          let movie = AVPlayer(url: url)
          movie.isMuted = !self.soundEnabled
          movie.actionAtItemEnd = .pause
          self.player = movie
          let fallback = AVPlayerLayer(player: movie)
          fallback.videoGravity = .resizeAspectFill
          fallback.frame = self.bounds
          self.layer?.addSublayer(fallback)
          self.picture = fallback
          if self.finished {
            movie.seek(to: CMTime(seconds: FlightRenderer.duration - 1.0 / 60, preferredTimescale: 600))
          }
        }
        self.updateVisibility()
        if !self.finished { self.scheduleEnd(after: FlightRenderer.duration) }
      }
    }
  }

  private func prepareScore() {
    guard let url = Bundle.main.url(forResource: "MerlinFlight", withExtension: "m4a") else { return }
    let score = AVPlayer(url: url)
    score.isMuted = !soundEnabled
    score.automaticallyWaitsToMinimizeStalling = false
    score.actionAtItemEnd = .pause
    player = score
    scoreReady = score.observe(\.status, options: [.initial, .new]) { [weak self] movie, _ in
      guard movie.status == .readyToPlay else { return }
      movie.preroll(atRate: 1) { _ in
        DispatchQueue.main.async { [weak self] in
          guard let self, self.player === movie else { return }
          self.scorePrimed = true
          self.updateVisibility()
        }
      }
    }
  }

  private func updateVisibility() {
    let visible = inView && window?.occlusionState.contains(.visible) == true
    canvas?.setVisible(visible)
    guard visible, !finished, let player else { player?.pause(); return }
    if let canvas {
      // The grains keep assembling during a camera hold. Anchor their cue to
      // the same host clock, including when scrolling back into the live view.
      guard scorePrimed, player.status == .readyToPlay else { return }
      let hostTime = CMClockGetTime(CMClockGetHostTimeClock())
      let time = CMTime(seconds: min(canvas.particleTime, FlightRenderer.duration), preferredTimescale: 48000)
      player.setRate(1, time: time, atHostTime: hostTime)
    } else {
      player.play()
    }
  }

  private func scheduleEnd(after seconds: Double) {
    due = CACurrentMediaTime()+seconds
    let work = DispatchWorkItem { [weak self] in self?.finish() }
    deadline = work
    DispatchQueue.main.asyncAfter(deadline: .now()+seconds, execute: work)
  }

  private func hold(_ held: Bool) {
    guard !finished else { return }
    if held {
      remaining = max(0,due-CACurrentMediaTime())
      deadline?.cancel()
      deadline = nil
    } else {
      scheduleEnd(after: remaining)
    }
  }

  private func finish() {
    guard window != nil, !finished else { return }
    finished = true
    deadline?.cancel()
    deadline = nil
    player?.pause()
    canvas?.finish()
    if canvas != nil {
      scoreReady = nil
      player = nil
    }
    onFinished?()
  }

  private func stop() {
    preparation = nil
    deadline?.cancel()
    deadline = nil
    if let keyMonitor { NSEvent.removeMonitor(keyMonitor) }
    keyMonitor = nil
    for observer in observers { NotificationCenter.default.removeObserver(observer) }
    observers.removeAll()
    canvas?.setVisible(false)
    canvas?.removeFromSuperview()
    canvas = nil
    scoreReady = nil
    scorePrimed = false
    player?.pause()
    picture?.removeFromSuperlayer()
    picture = nil
    player = nil
  }

  deinit { stop() }
}

import AppKit
import AVFoundation
import ExpoModulesCore
import MetalKit

final class MerlinWelcomeFilm: ExpoView {
  let onFinished = EventDispatcher()
  let onContinue = EventDispatcher()
  var inView = true {
    didSet {
      guard inView != oldValue else { return }
      canvas?.isPaused = !inView
      if !inView { player?.pause() }
      else if !finished { playScore() }
    }
  }
  let onToggleMute = EventDispatcher()
  var soundEnabled = false {
    didSet { player?.isMuted = !soundEnabled }
  }

  private var canvas: FlightCanvas?
  private var player: AVPlayer?
  private var scoreReady: NSKeyValueObservation?
  private var scorePrimed = false
  private var picture: AVPlayerLayer?
  private var keyMonitor: Any?
  private var resign: NSObjectProtocol?
  private var deadline: DispatchWorkItem?
  private var due = 0.0
  private var remaining = FlightRenderer.duration
  private var finished = false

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
    guard deadline == nil, canvas == nil, picture == nil, !finished else { return }
    wantsLayer = true
    layer?.masksToBounds = true
    if let url = Bundle.main.url(forResource: "MerlinFlight", withExtension: "mp4") {
      let movie = AVPlayer(url: url)
      movie.actionAtItemEnd = .pause
      movie.isMuted = !soundEnabled
      player = movie
    }
    var ancestor = superview
    while ancestor != nil && !(ancestor is MerlinSnowJourney) { ancestor = ancestor?.superview }
    let journey = ancestor as? MerlinSnowJourney
    if let device = MTLCreateSystemDefaultDevice(), let resources = Bundle.main.resourceURL,
       let renderer = try? FlightRenderer(device: device, resources: resources) {
      let view = FlightCanvas(device: device, renderer: renderer)
      view.journey = journey
      view.frame = bounds
      addSubview(view)
      canvas = view
      view.isPaused = !inView
      view.onHold = { [weak self] held in self?.hold(held) }
      resign = NotificationCenter.default.addObserver(forName: NSWindow.didResignKeyNotification,
                                                        object: window, queue: .main) { [weak view] _ in view?.releaseHold() }
    } else if let player {
      let fallback = AVPlayerLayer(player: player)
      fallback.videoGravity = .resizeAspectFill
      fallback.frame = bounds
      layer?.addSublayer(fallback)
      picture = fallback
    } else {
      DispatchQueue.main.async { [weak self] in self?.finish() }
      return
    }
    keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
      guard let self, self.inView, let window = self.window, window === (event.window ?? NSApp.keyWindow),
            event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty else { return event }
      if [53, 49, 125, 121].contains(event.keyCode) {
        if !event.isARepeat { self.finish(); self.onContinue([:]) }
        return nil
      }
      if event.charactersIgnoringModifiers?.lowercased() == "m" {
        if !event.isARepeat { self.onToggleMute([:]) }
        return nil
      }
      return event
    }
    if let player, canvas != nil {
      player.automaticallyWaitsToMinimizeStalling = false
      scoreReady = player.observe(\.status, options: [.initial, .new]) { [weak self] movie, _ in
        guard movie.status == .readyToPlay else { return }
        movie.preroll(atRate: 1) { _ in
          DispatchQueue.main.async { [weak self] in
            guard let self, self.player === movie else { return }
            self.scorePrimed = true
            if self.inView && !self.finished { self.playScore() }
          }
        }
      }
    } else if inView {
      player?.play()
    }
    scheduleEnd(after: FlightRenderer.duration)
  }

  private func playScore() {
    guard let player else { return }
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
    onFinished([:])
  }

  private func stop() {
    deadline?.cancel()
    deadline = nil
    if let keyMonitor { NSEvent.removeMonitor(keyMonitor) }
    keyMonitor = nil
    if let resign { NotificationCenter.default.removeObserver(resign) }
    resign = nil
    canvas?.isPaused = true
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

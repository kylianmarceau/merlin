import AppKit

// The GPUI shell's first-run film (WelcomeFilmView, packages/shell/macos),
// a native view a window hosts ("The Swift that stays" in docs/gpui/README.md).
// Rust calls these on the main thread; the film's events come back through
// the callback given when it was made, with the caller's context.

/// A film's event: the caller's context, then "finished", "continue" or
/// "toggleMute".
public typealias MerlinFilmEvent = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<CChar>) -> Void

/// A new film, retained for the caller (`merlin_film_release` lets go).
@_cdecl("merlin_film_new")
public func merlinFilmNew(_ context: UnsafeMutableRawPointer?, _ event: MerlinFilmEvent?) -> UnsafeMutableRawPointer {
  let film = WelcomeFilmView()
  let send = { (name: String) in name.withCString { event?(context, $0) } }
  film.onFinished = { send("finished") }
  film.onContinue = { send("continue") }
  film.onToggleMute = { send("toggleMute") }
  // The setup journey scrolls under the film: GPUI's view sorts the wheel
  // out by where the pointer is.
  film.onScroll = { [weak film] event in
    guard let content = film?.window?.contentView, let gpui = gpuiView(in: content) else { return }
    gpui.scrollWheel(with: event)
  }
  return Unmanaged.passRetained(film).toOpaque()
}

/// Whether the film shows (it plays only then) and whether its score sounds.
@_cdecl("merlin_film_set")
public func merlinFilmSet(_ film: UnsafeMutableRawPointer?, _ inView: Bool, _ sound: Bool) {
  guard let film else { return }
  let view = Unmanaged<WelcomeFilmView>.fromOpaque(film).takeUnretainedValue()
  view.inView = inView
  view.soundEnabled = sound
}

/// The window's GPUI view, which its native views sit beside.
private func gpuiView(in root: NSView) -> NSView? {
  if NSStringFromClass(type(of: root)) == "GPUIView" { return root }
  for child in root.subviews {
    if let found = gpuiView(in: child) { return found }
  }
  return nil
}

/// Silences the film's events and lets go of the caller's reference.
@_cdecl("merlin_film_release")
public func merlinFilmRelease(_ film: UnsafeMutableRawPointer?) {
  guard let film else { return }
  let view = Unmanaged<WelcomeFilmView>.fromOpaque(film).takeRetainedValue()
  view.onFinished = nil
  view.onContinue = nil
  view.onToggleMute = nil
  view.onScroll = nil
}

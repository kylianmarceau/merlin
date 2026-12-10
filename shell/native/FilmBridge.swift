import AppKit

// The GPUI shell's first-run film (WelcomeFilmView, packages/shell/macos),
// a native view a window hosts (decision D8 of docs/GPUI_PORT_PLAN.md).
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

/// Silences the film's events and lets go of the caller's reference.
@_cdecl("merlin_film_release")
public func merlinFilmRelease(_ film: UnsafeMutableRawPointer?) {
  guard let film else { return }
  let view = Unmanaged<WelcomeFilmView>.fromOpaque(film).takeRetainedValue()
  view.onFinished = nil
  view.onContinue = nil
  view.onToggleMute = nil
}

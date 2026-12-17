import AppKit
import ExpoModulesCore

/// The React shell's film: WelcomeFilmView, with its callbacks as events.
final class MerlinWelcomeFilm: ExpoView {
  let onFinished = EventDispatcher()
  let onContinue = EventDispatcher()
  let onToggleMute = EventDispatcher()
  private let film = WelcomeFilmView()
  var inView: Bool {
    get { film.inView }
    set { film.inView = newValue }
  }
  var soundEnabled: Bool {
    get { film.soundEnabled }
    set { film.soundEnabled = newValue }
  }

  required init(appContext: AppContext? = nil) {
    super.init(appContext: appContext)
    film.onFinished = { [weak self] in self?.onFinished([:]) }
    film.onContinue = { [weak self] in self?.onContinue([:]) }
    film.onToggleMute = { [weak self] in self?.onToggleMute([:]) }
    addSubview(film)
  }

  override func layout() {
    super.layout()
    film.frame = bounds
  }
}

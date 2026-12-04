import AppKit
import ExpoModulesCore
import ServiceManagement
import UniformTypeIdentifiers

// System integration the Settings sheet controls: Finder file icons, the
// default browser, opening at login, thin scroll bars, the ⌘Q warning and the
// Bookmarks menu (the app icon is in AppIcons.swift). Each reads and writes
// macOS state only; the choices themselves are shell preferences
// (MerlinShell.* defaults).

enum ShellDefaults {
  static func string(_ key: String) -> String? { UserDefaults.standard.string(forKey: "MerlinShell.\(key)") }
  static func set(_ key: String, _ value: String?) {
    if let value { UserDefaults.standard.set(value, forKey: "MerlinShell.\(key)") }
    else { UserDefaults.standard.removeObject(forKey: "MerlinShell.\(key)") }
  }
}

enum FileIcons {
  private static var cache: [String: String] = [:]

  /// The Finder icon for files with this extension, as a PNG data URL at twice `size`.
  static func dataURL(ext: String, size: Double) -> String? {
    let key = "\(ext.lowercased())@\(size)"
    if let hit = cache[key] { return hit }
    let type = UTType(filenameExtension: ext) ?? .data
    let icon = NSWorkspace.shared.icon(for: type)
    let pixels = Int(size * 2)
    guard pixels > 0, let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
                                                  samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                                                  bytesPerRow: 0, bitsPerPixel: 0) else { return nil }
    rep.size = NSSize(width: size, height: size)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    icon.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
    NSGraphicsContext.restoreGraphicsState()
    guard let png = rep.representation(using: .png, properties: [:]) else { return nil }
    let url = "data:image/png;base64,\(png.base64EncodedString())"
    cache[key] = url
    return url
  }
}

enum DefaultBrowser {
  static var isDefault: Bool {
    guard let probe = URL(string: "https://example.com"),
          let handler = NSWorkspace.shared.urlForApplication(toOpen: probe) else { return false }
    return Bundle(url: handler)?.bundleIdentifier == Bundle.main.bundleIdentifier
  }

  /// Asks macOS to make this app the browser; macOS confirms with the person first.
  static func make(_ done: @escaping (Bool) -> Void) {
    let app = Bundle.main.bundleURL
    NSWorkspace.shared.setDefaultApplication(at: app, toOpenURLsWithScheme: "http") { _ in
      NSWorkspace.shared.setDefaultApplication(at: app, toOpenURLsWithScheme: "https") { _ in
        DispatchQueue.main.async { done(isDefault) }
      }
    }
  }
}

enum LoginItem {
  /// "enabled", "requiresApproval", "notRegistered" or "notFound".
  static var status: String {
    switch SMAppService.mainApp.status {
    case .enabled: "enabled"
    case .requiresApproval: "requiresApproval"
    case .notFound: "notFound"
    default: "notRegistered"
    }
  }

  static func set(_ on: Bool) throws {
    if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
  }
}

// Thin scroll bars: AppKit, and Chromium's pages with it, draw overlay
// scrollers whatever System Settings says. Chromium sends the preferred style
// to its renderers when the system notification below arrives. From Ardia's
// ThinScrollBars (Apache License 2.0).
enum ThinScrollBars {
  private static var thin = false
  private static var installed = false
  private static let selector = #selector(getter: NSScroller.preferredScrollerStyle)

  static func set(_ on: Bool) {
    guard on != thin else { return }
    if on { install() }
    guard installed else { return }
    thin = on
    NotificationCenter.default.post(name: NSScroller.preferredScrollerStyleDidChangeNotification, object: nil)
  }

  private static func install() {
    guard !installed, let method = class_getClassMethod(NSScroller.self, selector) else { return }
    typealias Preferred = @convention(c) (AnyClass, Selector) -> Int
    let system = unsafeBitCast(method_getImplementation(method), to: Preferred.self)
    let preferred: @convention(block) (AnyClass) -> Int = { scroller in
      thin ? NSScroller.Style.overlay.rawValue : system(scroller, selector)
    }
    method_setImplementation(method, imp_implementationWithBlock(preferred))
    installed = true
  }
}

// "Warn before quitting": the Quit item's ⌘Q asks first. The item keeps its
// place and title; only its target changes, and the original action runs
// once the person agrees. Quitting from the Dock is not asked about.
final class QuitGuard: NSObject, NSMenuItemValidation {
  static let shared = QuitGuard()
  var onSuppressed: (() -> Void)?
  private weak var item: NSMenuItem?
  private var originalAction: Selector?
  private weak var originalTarget: AnyObject?

  func install() {
    guard item == nil, let quit = Self.findQuitItem() else { return }
    item = quit
    originalAction = quit.action
    originalTarget = quit.target as AnyObject?
    quit.target = self
    quit.action = #selector(confirm(_:))
  }

  private static func findQuitItem() -> NSMenuItem? {
    guard let app = NSApp.mainMenu?.items.first?.submenu else { return nil }
    return app.items.first { $0.keyEquivalent == "q" && $0.keyEquivalentModifierMask == .command }
  }

  func validateMenuItem(_ menuItem: NSMenuItem) -> Bool { true }

  @objc func confirm(_ sender: Any?) {
    if ShellDefaults.string("warnBeforeQuitting") == "on" {
      let alert = NSAlert()
      let name = Bundle.main.object(forInfoDictionaryKey: "CFBundleName") as? String ?? "Merlin"
      alert.messageText = "Are you sure you want to quit \(name)?"
      alert.informativeText = "Your windows and tabs open again the next time you start it, if Settings › General says so."
      alert.addButton(withTitle: "Quit")
      alert.addButton(withTitle: "Cancel")
      alert.showsSuppressionButton = true
      alert.suppressionButton?.title = "Don't ask again"
      let response = alert.runModal()
      if alert.suppressionButton?.state == .on {
        ShellDefaults.set("warnBeforeQuitting", nil)
        onSuppressed?()
      }
      guard response == .alertFirstButtonReturn else { return }
    }
    if let action = originalAction, NSApp.sendAction(action, to: originalTarget, from: item) { return }
    NSApp.terminate(nil)
  }
}

// Menu bar items Chromium adds that do nothing in Merlin or read as Chrome:
// the address bar's Lens, AI Mode and search-tools toggles (Merlin's address
// field has none of them), vertical tabs (Merlin has its own sidebar), Cast
// (off), Name Window and the Window menu's Extensions page. Chromium's main
// menu items carry their command IDs as tags. They are hidden again whenever
// the menu bar opens, as Chromium updates its menus as they open.
enum MenuTidy {
  private static let hiddenTags: Set<Int> = [
    40282,  // IDC_SHOW_GOOGLE_LENS_SHORTCUT
    40299,  // IDC_SHOW_AI_MODE_OMNIBOX_BUTTON
    40296,  // IDC_SHOW_SEARCH_TOOLS
    34058,  // IDC_TOGGLE_VERTICAL_TABS
    34061,  // IDC_TOGGLE_VERTICAL_TABS_COLLAPSE
    35011,  // IDC_ROUTE_MEDIA
    34049,  // IDC_NAME_WINDOW
    40022,  // IDC_MANAGE_EXTENSIONS
  ]
  private static let fullScreenTag = 34030  // IDC_FULLSCREEN
  private static var observer: NSObjectProtocol?

  static func install() {
    tidy()
    guard observer == nil else { return }
    observer = NotificationCenter.default.addObserver(forName: NSMenu.didBeginTrackingNotification, object: nil, queue: .main) { _ in
      tidy()
      // Chromium fills its tab list as the menu opens; tidy what it added.
      DispatchQueue.main.async { tidy() }
    }
  }

  private static func tidy() {
    guard let menu = NSApp.mainMenu else { return }
    for item in menu.items { if let submenu = item.submenu { tidy(submenu) } }
  }

  private static func tidy(_ menu: NSMenu) {
    var touched = false
    // AppKit adds its own Enter Full Screen to a View menu that already has Chromium's.
    let chromiumFullScreen = menu.items.contains { $0.tag == fullScreenTag }
    for item in menu.items where item.title.hasPrefix("chrome://newtab") || item.title.hasPrefix("chrome://new-tab-page") {
      // The Tab menu lists the window's tabs; a new tab has no title, and Chromium fell back to its raw address.
      item.title = "New Tab"
    }
    for item in menu.items {
      let appKitFullScreen = chromiumFullScreen && item.tag != fullScreenTag
        && item.action == #selector(NSWindow.toggleFullScreen(_:))
      if hiddenTags.contains(item.tag) || appKitFullScreen {
        if !item.isHidden { item.isHidden = true }
        touched = true
      }
      if let submenu = item.submenu { tidy(submenu) }
    }
    guard touched else { return }
    // A separator with nothing left between it and the previous one, the
    // start or the end of the menu goes too. Only in menus we took items
    // from, so one that fills in later (History) keeps its separators.
    var previousWasSeparator = true
    var trailing: NSMenuItem?
    for item in menu.items where !item.isHidden {
      if item.isSeparatorItem {
        if previousWasSeparator { item.isHidden = true; continue }
        previousWasSeparator = true
        trailing = item
      } else {
        previousWasSeparator = false
        trailing = nil
      }
    }
    trailing?.isHidden = true
  }
}

enum BookmarksMenu {
  static func setHidden(_ hidden: Bool) {
    NSApp.mainMenu?.items.first { $0.submenu?.title == "Bookmarks" || $0.title == "Bookmarks" }?.isHidden = hidden
  }
}

// Reports whether its window is in macOS full screen (not a page's own
// fullscreen, which Chromium reports in the snapshot).
final class MerlinWindowState: ExpoView {
  let onFullScreen = EventDispatcher()
  // Whether the window is in front (key), and which of its edges meet the
  // screen's, so the hidden tabs' edge strip can be wider when they don't.
  let onWindowState = EventDispatcher()
  private var observers: [NSObjectProtocol] = []
  private var titleWatch: NSKeyValueObservation?
  // The traffic lights. Hidden while the tabs are, as in Dia, and shown again
  // when the tabs peek in from the edge. Never hidden in macOS full screen,
  // where they live in the menu bar's drop-down title bar.
  var windowButtons = true { didSet { applyButtons() } }
  // A browser tab strip can set the center from the top of the content view.
  // Zero lets AppKit place the buttons.
  var windowButtonsCenter = 0.0 { didSet { applyButtons() } }
  private var buttonPositions: [NSWindow.ButtonType: (button: NSButton, original: CGFloat, placed: CGFloat)] = [:]
  private var observedButtons: [NSWindow.ButtonType: (button: NSButton, observer: NSObjectProtocol)] = [:]
  // The window's name in the Window menu and Mission Control: the front tab's
  // title, as in Dia. Chromium names every window "Merlin" whenever a tab
  // changes, so the name is put back each time it does.
  var windowTitle: String? { didSet { applyTitle() } }

  private func observeFrame(of button: NSButton, kind: NSWindow.ButtonType) {
    if let prior = observedButtons[kind] {
      if prior.button === button { return }
      NotificationCenter.default.removeObserver(prior.observer)
    }
    button.postsFrameChangedNotifications = true
    let observer = NotificationCenter.default.addObserver(forName: NSView.frameDidChangeNotification,
                                                          object: button, queue: .main) { [weak self, weak button] _ in
      guard let self, let button, let placed = self.buttonPositions[kind], placed.button === button,
            placed.placed != button.frame.minY else { return }
      // AppKit retiles the title bar as a group, including after title and visibility changes.
      DispatchQueue.main.async { [weak self] in self?.applyButtons() }
    }
    observedButtons[kind] = (button, observer)
  }

  private func applyButtons(restorePositions: Bool = false) {
    guard let window, let content = window.contentView else { return }
    let fullScreen = window.styleMask.contains(.fullScreen)
    let hide = !windowButtons && !fullScreen
    for kind in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
      guard let button = window.standardWindowButton(kind), let parent = button.superview else { continue }
      if button.isHidden != hide { button.isHidden = hide }
      let current = button.frame.origin
      let previous = buttonPositions[kind]
      let original: CGFloat
      if let previous, previous.button === button, previous.placed == current.y {
        original = previous.original
      } else {
        original = current.y
      }
      if fullScreen || restorePositions || hide || windowButtonsCenter <= 0 {
        buttonPositions[kind] = nil
        if original != current.y { button.setFrameOrigin(NSPoint(x: current.x, y: original)) }
        continue
      }
      observeFrame(of: button, kind: kind)
      let depth = CGFloat(windowButtonsCenter)
      let y = content.isFlipped ? content.bounds.minY + depth : content.bounds.maxY - depth
      let center = parent.convert(NSPoint(x: 0, y: y), from: content)
      let origin = center.y - button.frame.height / 2
      buttonPositions[kind] = (button, original, origin)
      if current.y != origin { button.setFrameOrigin(NSPoint(x: current.x, y: origin)) }
    }
  }

  private func applyTitle() {
    guard let window, let title = windowTitle, !title.isEmpty, window.title != title else { return }
    window.title = title
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    observers.forEach(NotificationCenter.default.removeObserver)
    observers = []
    titleWatch = nil
    buttonPositions.removeAll()
    observedButtons.values.forEach { NotificationCenter.default.removeObserver($0.observer) }
    observedButtons.removeAll()
    lastState = nil
    guard let window else { return }
    observers.append(NotificationCenter.default.addObserver(forName: NSWindow.willEnterFullScreenNotification,
                                                             object: window, queue: .main) { [weak self] _ in
      self?.applyButtons(restorePositions: true)
    })
    for name in [NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification] {
      observers.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
        self?.report()
        self?.applyButtons()
        self?.reportState()
      })
    }
    for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification, NSWindow.didMoveNotification,
                 NSWindow.didResizeNotification, NSWindow.didChangeScreenNotification, NSApplication.didBecomeActiveNotification,
                 NSApplication.didResignActiveNotification] {
      let object: Any? = name.rawValue.hasPrefix("NSApplication") ? nil : window
      observers.append(NotificationCenter.default.addObserver(forName: name, object: object, queue: .main) { [weak self] _ in
        self?.applyButtons()
        self?.reportState()
      })
    }
    for (name, object) in [(NSWindow.didChangeOcclusionStateNotification, window as AnyObject?),
                           (.NSProcessInfoPowerStateDidChange, nil)] {
      observers.append(NotificationCenter.default.addObserver(forName: name, object: object, queue: .main) { [weak self] _ in
        self?.reportState()
      })
    }
    titleWatch = window.observe(\.title, options: [.new]) { [weak self] _, _ in
      DispatchQueue.main.async { self?.applyTitle() }
    }
    report()
    applyTitle()
    applyButtons()
    reportState()
  }

  private func report() {
    onFullScreen(["fullScreen": window?.styleMask.contains(.fullScreen) ?? false])
  }

  private var lastState: (key: Bool, ambientMotion: Bool, leftEdge: Bool, topEdge: Bool, windowButtonsMaxCenter: Double)?
  private func reportState() {
    guard let window else { return }
    let screen = (window.screen ?? NSScreen.main)?.visibleFrame ?? .zero
    let frame = window.frame
    let slack: CGFloat = 2
    let state = (
      key: window.isKeyWindow && NSApp.isActive,
      ambientMotion: window.occlusionState.contains(.visible) && !ProcessInfo.processInfo.isLowPowerModeEnabled,
      leftEdge: frame.minX <= screen.minX + slack,
      topEdge: frame.maxY >= screen.maxY - slack,
      windowButtonsMaxCenter: Double(windowButtonsMaxCenter(in: window))
    )
    if let lastState, state == lastState { return }
    lastState = state
    onWindowState(["key": state.key, "ambientMotion": state.ambientMotion, "leftEdge": state.leftEdge, "topEdge": state.topEdge,
                   "windowButtonsMaxCenter": state.windowButtonsMaxCenter])
  }

  // A button can draw past the title bar, but it stops taking clicks there.
  private func windowButtonsMaxCenter(in window: NSWindow) -> CGFloat {
    guard let content = window.contentView, let button = window.standardWindowButton(.closeButton),
          let titlebar = button.superview else { return 0 }
    let region = titlebar.convert(titlebar.bounds, to: content)
    let bottom = content.isFlipped ? region.maxY - content.bounds.minY : content.bounds.maxY - region.minY
    return max(0, floor(bottom - button.frame.height / 2))
  }

  override func hitTest(_ point: NSPoint) -> NSView? { nil }
}


enum SetupSystem {
  private static var checkingDefault = false

  static func checkDefaultTrial() {
    let key = "MerlinShell.defaultBrowserCheckIn"
    guard !checkingDefault, NSApp.isActive,
      let value = UserDefaults.standard.string(forKey: key),
      let due = Double(value), due <= Date().timeIntervalSince1970 * 1000,
      let window = NSApp.keyWindow, window.attachedSheet == nil else { return }
    if !DefaultBrowser.isDefault {
      UserDefaults.standard.removeObject(forKey: key)
      return
    }
    checkingDefault = true
    let alert = NSAlert()
    alert.messageText = "Keep Merlin as your default browser?"
    alert.informativeText = "Your seven-day trial is complete. You can keep Merlin or choose a different browser in System Settings."
    alert.addButton(withTitle: "Keep Merlin")
    alert.addButton(withTitle: "Open System Settings")
    alert.beginSheetModal(for: window) { result in
      checkingDefault = false
      UserDefaults.standard.removeObject(forKey: key)
      if result == .alertSecondButtonReturn,
        let settings = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.systempreferences") {
        NSWorkspace.shared.open(settings)
      }
    }
  }

  private static let dock = "com.apple.dock" as CFString
  private static let apps = "persistent-apps" as CFString

  private static var dockItems: [[String: Any]]? {
    CFPreferencesCopyAppValue(apps, dock) as? [[String: Any]]
  }

  static var inDock: Bool {
    let bundleID = Bundle.main.bundleIdentifier
    return dockItems?.contains { item in
      guard let data = item["tile-data"] as? [String: Any] else { return false }
      if let id = data["bundle-identifier"] as? String, id == bundleID { return true }
      guard let file = data["file-data"] as? [String: Any],
            let path = file["_CFURLString"] as? String,
            let url = URL(string: path) else { return false }
      return url.standardizedFileURL == Bundle.main.bundleURL.standardizedFileURL
    } ?? false
  }

  static func addToDock() throws -> Bool {
    if inDock { return true }
    guard var items = dockItems, let bundleID = Bundle.main.bundleIdentifier,
          !Bundle.main.bundleURL.path.contains("/AppTranslocation/") else {
      throw setupError("Open Merlin from Applications, then choose Keep in Dock again.")
    }
    items.append([
      "tile-type": "file-tile",
      "tile-data": [
        "bundle-identifier": bundleID,
        "file-label": "Merlin",
        "file-data": ["_CFURLString": Bundle.main.bundleURL.absoluteString, "_CFURLStringType": 15],
      ],
    ])
    CFPreferencesSetAppValue(apps, items as CFArray, dock)
    guard CFPreferencesAppSynchronize(dock), inDock else {
      throw setupError("The Dock did not save the change. You can use Options › Keep in Dock from Merlin’s Dock menu.")
    }
    NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock").first?.terminate()
    return true
  }

  static func installCli() throws -> String {
    let files = FileManager.default
    let bin = files.homeDirectoryForCurrentUser.appendingPathComponent(".local/bin", isDirectory: true)
    let link = bin.appendingPathComponent("merlin")
    let source = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/merlin")
    guard files.isExecutableFile(atPath: source.path), !source.path.contains("/AppTranslocation/"),
          !source.path.hasPrefix("/Volumes/") else {
      throw setupError("Move Merlin to Applications before installing the command-line tool.")
    }
    try files.createDirectory(at: bin, withIntermediateDirectories: true)
    if (try? files.destinationOfSymbolicLink(atPath: link.path)) == source.path { return link.path }
    do {
      // Creating the link fails atomically if there is already a command at that path.
      try files.createSymbolicLink(at: link, withDestinationURL: source)
    } catch {
      throw setupError("Couldn’t install merlin at ~/.local/bin/merlin. Check whether that path is already in use.")
    }
    return link.path
  }

  private static func setupError(_ message: String) -> NSError {
    NSError(domain: "MerlinSetup", code: 1, userInfo: [NSLocalizedDescriptionKey: message])
  }
}

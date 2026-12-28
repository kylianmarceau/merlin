import AppKit

// Merlin's app icons use the painted tulip in seventeen colourways. The PNGs
// from shell/resources/AppIcons are bundled as MerlinAppIcon-<id>.png.
// Partly adapted from Ardia's AppIcons (packages/shell/ios,
// Apache License 2.0, Copyright 2026 Mantra Patel; see NOTICE). As in
// Ardia, the chosen icon is a preference: the Dock shows it
// while Merlin runs (NSApp.applicationIconImage) and, through the Dock tile
// plug-in (this folder), after Merlin quits. The bundle itself is never
// modified, so its signature stays intact.
//
// The GPUI shell's own side is shell/crates/merlin-shell/src/app_icon.rs
// and merlin-state's app_icons.rs, which keep the same list; this file and
// IconStyle are compiled into the Dock tile plug-in, so they use AppKit
// only.

enum AppIcons {
  struct Variant { let id: String; let name: String }

  /// The shell preference that stores the choice. An absent or unknown choice uses the default.
  static let defaultsKey = "MerlinShell.appIcon"
  /// Posted to the Dock plug-in when the choice changes.
  static func changedNotification(bundleId: String) -> Notification.Name { .init("\(bundleId).AppIconChanged") }

  /// In Settings order. "default" is the bundle's icon.
  static let variants: [Variant] = [
    Variant(id: "default", name: "Paper"),
    Variant(id: "ink", name: "Ink"),
    Variant(id: "butter", name: "Butter"),
    Variant(id: "poppy", name: "Poppy"),
    Variant(id: "blush", name: "Blush"),
    Variant(id: "raspberry", name: "Raspberry"),
    Variant(id: "sunshine", name: "Sunshine"),
    Variant(id: "tangerine", name: "Tangerine"),
    Variant(id: "parade", name: "Parade"),
    Variant(id: "mint", name: "Mint"),
    Variant(id: "cobalt", name: "Cobalt"),
    Variant(id: "lilac", name: "Lilac"),
    Variant(id: "crocus", name: "Crocus"),
    Variant(id: "snow", name: "Snow"),
    Variant(id: "terracotta", name: "Terracotta"),
    Variant(id: "night-queen", name: "Queen of Night"),
    Variant(id: "midnight", name: "Midnight"),
  ]

  /// Saved choices from earlier releases fall back to Paper.
  static func validated(_ id: String?) -> String {
    guard let id, variants.contains(where: { $0.id == id }) else { return "default" }
    return id
  }

  static var current: String { validated(UserDefaults.standard.string(forKey: defaultsKey)) }

  /// What the Dock should show for a choice, or nil for the bundle's own icon.
  /// macOS's Tinted and Clear icon styles restyle only the bundle's icon, so
  /// every choice steps aside for them. Otherwise even the default, which is the
  /// bundle's icon, is drawn from its picture: given nil, AppKit and the Dock
  /// show the icon macOS cached for the bundle, and that can be an older
  /// Merlin's (the bundle version is Chromium's, the same across releases).
  static func dockImage(for id: String) -> NSImage? {
    IconStyle.restylesIcons(theme: IconStyle.systemTheme) ? nil : image(shown(for: id))
  }

  /// The default is a black tulip on white, and turns into Ink where macOS has icons dark.
  static func shown(for id: String) -> String { id == "default" && IconStyle.wearsDark ? "ink" : id }

  private static var styleWatcher: IconStyleWatcher?

  /// At launch: show the saved choice and follow icon style changes.
  static func restore() {
    if styleWatcher == nil { styleWatcher = IconStyleWatcher { apply() } }
    apply()
  }

  static func set(_ id: String) {
    let id = validated(id)
    // Stored even for the default, so the Dock plug-in can tell "default" from
    // "couldn't read Merlin's preferences".
    UserDefaults.standard.set(id, forKey: defaultsKey)
    apply()
    if let bundleId = Bundle.main.bundleIdentifier {
      DistributedNotificationCenter.default().postNotificationName(
        changedNotification(bundleId: bundleId), object: nil, userInfo: ["icon": id], deliverImmediately: true)
    }
  }

  private static func apply() {
    NSApp.applicationIconImage = dockImage(for: current)
  }

  // MARK: Artwork

  /// Where the PNGs are: this app, or the app a Dock plug-in belongs to.
  static var resources: Bundle = .main {
    didSet { cache.removeAll() }
  }

  private static var cache: [String: NSImage] = [:]

  static func fileName(_ id: String) -> String { "MerlinAppIcon-\(id)" }

  /// The icon with its transparent margin.
  static func image(_ id: String) -> NSImage? {
    if let hit = cache[id] { return hit }
    let made = resources.url(forResource: fileName(id), withExtension: "png").flatMap(NSImage.init(contentsOf:))
      ?? (id == "default" ? NSWorkspace.shared.icon(forFile: resources.bundlePath) : nil)
    if let made { cache[id] = made }
    return made
  }

  /// Settings' choices, each with a PNG preview drawn at twice `size`.
  static func choices(size: CGFloat) -> [[String: String]] {
    variants.compactMap { variant in
      guard let picture = image(variant.id), let preview = pngDataURL(picture, size: size) else { return nil }
      return ["id": variant.id, "name": variant.name, "preview": preview]
    }
  }

  private static func pngDataURL(_ image: NSImage, size: CGFloat) -> String? {
    let pixels = Int(size * 2)
    guard pixels > 0, let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
                                                  samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                                                  bytesPerRow: 0, bitsPerPixel: 0) else { return nil }
    rep.size = NSSize(width: size, height: size)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSGraphicsContext.current?.imageInterpolation = .high
    image.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
    NSGraphicsContext.restoreGraphicsState()
    guard let png = rep.representation(using: .png, properties: [:]) else { return nil }
    return "data:image/png;base64,\(png.base64EncodedString())"
  }
}

/// macOS 26's icon style (System Settings › Appearance › Icon & widget style).
enum IconStyle {
  static let defaultsKey = "AppleIconAppearanceTheme"
  static let modeKey = "AppleInterfaceStyle"

  static func restylesIcons(theme: String?) -> Bool {
    guard let theme else { return false }
    return theme.hasPrefix("Tinted") || theme.hasPrefix("Clear")
  }

  /// Icons are dark always, or with the rest of the screen.
  static var wearsDark: Bool {
    systemTheme == "RegularDark"
      || (systemTheme == "RegularAutomatic" && UserDefaults.standard.string(forKey: modeKey) == "Dark")
  }

  static var systemTheme: String? { UserDefaults.standard.string(forKey: defaultsKey) }
}

/// Calls back when the icon style changes.
final class IconStyleWatcher: NSObject {
  private let defaults: UserDefaults
  private let onChange: () -> Void
  private static let keys = [IconStyle.defaultsKey, IconStyle.modeKey]

  init(_ defaults: UserDefaults = .standard, onChange: @escaping () -> Void) {
    self.defaults = defaults
    self.onChange = onChange
    super.init()
    for key in Self.keys { defaults.addObserver(self, forKeyPath: key, options: [], context: nil) }
  }

  deinit {
    for key in Self.keys { defaults.removeObserver(self, forKeyPath: key) }
  }

  override func observeValue(forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?,
                             context: UnsafeMutableRawPointer?) {
    DispatchQueue.main.async { [weak self] in self?.onChange() }
  }
}

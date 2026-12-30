import AppKit

// The GPUI shell's way into WebKitPages (WebKitPages.swift), the Swift
// that shows the sites Chromium can't play ("The Swift that stays" in
// docs/gpui/README.md). Rust calls these C functions on the main thread;
// WebKit's events come back through one listener as a name and a JSON body,
// as the React shell's module sends them. Built with WebKitPages.swift and
// its neighbours into libMerlinNative.a by merlin-macos's build script.

/// A listener for WebKit's events: `name`, then its body as JSON.
public typealias MerlinWebKitListener = @convention(c) (UnsafePointer<CChar>, UnsafePointer<CChar>) -> Void
/// An answer to a request that takes a while: the caller's context, then
/// an error ("" for none) or "1"/"0".
public typealias MerlinWebKitDone = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<CChar>) -> Void

private func string(_ text: UnsafePointer<CChar>?) -> String {
  text.map { String(cString: $0) } ?? ""
}

@_cdecl("merlin_webkit_listen")
public func merlinWebKitListen(_ listener: MerlinWebKitListener?) {
  guard let listener else {
    WebKitPages.shared.emit = nil
    return
  }
  PageScrollBars.followPreference()
  WebKitPages.shared.emit = { name, body in
    let data = (try? JSONSerialization.data(withJSONObject: body)) ?? Data("{}".utf8)
    let json = String(decoding: data, as: UTF8.self)
    name.withCString { name in json.withCString { json in listener(name, json) } }
  }
}

/// The tab, the page a link was clicked on and the link: whether it opens in
/// a new tab instead of there.
public typealias MerlinWebKitLinkLeaves =
  @convention(c) (UnsafePointer<CChar>, UnsafePointer<CChar>, UnsafePointer<CChar>) -> Bool

@_cdecl("merlin_webkit_link_leaves")
public func merlinWebKitLinkLeaves(_ leaves: MerlinWebKitLinkLeaves?) {
  guard let leaves else {
    WebKitPages.shared.linkLeaves = nil
    return
  }
  WebKitPages.shared.linkLeaves = { tab, page, url in
    tab.withCString { tab in page.withCString { page in url.withCString { url in leaves(tab, page, url) } } }
  }
}

/// Loads `url` in the tab's page, making the page if it has none. `data` is
/// the tab's space data; "" keeps the page's own.
@_cdecl("merlin_webkit_load")
public func merlinWebKitLoad(_ tab: UnsafePointer<CChar>?, _ url: UnsafePointer<CChar>?, _ ephemeral: Bool,
                             _ data: UnsafePointer<CChar>?) {
  WebKitPages.shared.load(tabId: string(tab), url: string(url), ephemeral: ephemeral, data: string(data))
}

/// A space's data was deleted: its pages close and its store goes.
@_cdecl("merlin_webkit_remove_data")
public func merlinWebKitRemoveData(_ data: UnsafePointer<CChar>?, _ context: UnsafeMutableRawPointer?,
                                   _ done: MerlinWebKitDone?) {
  WebKitPages.shared.removeData(string(data)) { error in
    (error ?? "").withCString { done?(context, $0) }
  }
}

/// Clear Browsing Data in WebKit (`MerlinWebKitData.clear`): the request is
/// the JSON MerlinShellAPI.h describes; `done` gets "" or an error.
@_cdecl("merlin_webkit_clear")
public func merlinWebKitClear(_ json: UnsafePointer<CChar>?, _ context: UnsafeMutableRawPointer?,
                              _ done: MerlinWebKitDone?) {
  WebKitData.clear(string(json)) { error in
    (error ?? "").withCString { done?(context, $0) }
  }
}

/// back, forward, reload, reloadFromOrigin or stop, or one of the page
/// controls (WebKitPageTools.swift).
@_cdecl("merlin_webkit_command")
public func merlinWebKitCommand(_ tab: UnsafePointer<CChar>?, _ command: UnsafePointer<CChar>?) {
  WebKitPages.shared.page(string(tab))?.run(string(command))
}

/// Looks for `text` in the page; a "find" event says how many there are.
@_cdecl("merlin_webkit_find")
public func merlinWebKitFind(_ tab: UnsafePointer<CChar>?, _ text: UnsafePointer<CChar>?, _ forward: Bool) {
  WebKitPages.shared.page(string(tab))?.find(string(text), forward: forward)
}

/// Keys go to the page again, after the address field or a panel.
@_cdecl("merlin_webkit_focus")
public func merlinWebKitFocus(_ tab: UnsafePointer<CChar>?) {
  WebKitPages.shared.page(string(tab))?.focus()
}

/// Runs Merlin's own script in the page, in a world its scripts can't see, and
/// answers the text it came to, or "" for anything else.
@_cdecl("merlin_webkit_run")
public func merlinWebKitRun(_ tab: UnsafePointer<CChar>?, _ script: UnsafePointer<CChar>?,
                            _ context: UnsafeMutableRawPointer?, _ done: MerlinWebKitDone?) {
  guard let page = WebKitPages.shared.page(string(tab)) else { return "".withCString { done?(context, $0) } }
  page.webView.evaluateJavaScript(string(script), in: nil, in: .defaultClient) { result in
    let text = (try? result.get()) as? String
    (text ?? "").withCString { done?(context, $0) }
  }
}

/// Puts the page to sleep when nothing plays in it; answers "1" or "0".
@_cdecl("merlin_webkit_sleep")
public func merlinWebKitSleep(_ tab: UnsafePointer<CChar>?, _ url: UnsafePointer<CChar>?,
                              _ context: UnsafeMutableRawPointer?, _ done: MerlinWebKitDone?) {
  WebKitPages.shared.sleep(tabId: string(tab), expectedURL: string(url)) { slept in
    (slept ? "1" : "0").withCString { done?(context, $0) }
  }
}

/// The tab closed or went back to Chromium: the page and its media stop.
@_cdecl("merlin_webkit_close")
public func merlinWebKitClose(_ tab: UnsafePointer<CChar>?) {
  WebKitPages.shared.close(tabId: string(tab))
}

/// A private window opened or closed; the last to close ends the session.
@_cdecl("merlin_webkit_private_window")
public func merlinWebKitPrivateWindow(_ window: UnsafePointer<CChar>?, _ open: Bool, _ data: UnsafePointer<CChar>?) {
  WebKitPages.shared.privateWindow(string(window), open: open, data: string(data))
}

/// Settings › General › Automatic Picture in Picture.
@_cdecl("merlin_webkit_auto_pip")
public func merlinWebKitAutoPip(_ on: Bool) {
  WebKitPages.shared.autoPip = on
}

/// A new host view, retained for the caller (who releases it).
@_cdecl("merlin_webkit_host_new")
public func merlinWebKitHostNew() -> UnsafeMutableRawPointer {
  Unmanaged.passRetained(MerlinWebKitHost(frame: NSRect(x: 0, y: 0, width: 100, height: 100))).toOpaque()
}

/// Which tab the host shows ("" for none), and whether it is the window's
/// active page, which takes the keys when it appears.
@_cdecl("merlin_webkit_host_show")
public func merlinWebKitHostShow(_ host: UnsafeMutableRawPointer?, _ tab: UnsafePointer<CChar>?, _ active: Bool) {
  guard let host else { return }
  let view = Unmanaged<MerlinWebKitHost>.fromOpaque(host).takeUnretainedValue()
  let tabID = string(tab)
  guard view.tabID != tabID || view.active != active else { return }
  view.tabID = tabID
  view.active = active
  view.bind()
}

/// Places a tab's WebKit page where GPUI lays out the page slot, as the
/// React shell's MerlinWebKitPageView does. The page lives on in WebKitPages
/// while no host shows it, and never leaves its window on a tab switch: it
/// moves between this view and the window's parking view, or WebKit drops
/// the layer that shows protected video.
final class MerlinWebKitHost: NSView, WebKitPageHost {
  var tabID = ""
  var active = false
  private weak var shown: MerlinWKWebView?
  private var wasActive = false
  private var inlineFrame: NSRect?

  override init(frame: NSRect) {
    super.init(frame: frame)
    wantsLayer = true
    WebKitPages.shared.hosts.add(self)
  }

  required init?(coder: NSCoder) { nil }

  func bind() {
    guard window != nil, !tabID.isEmpty, let page = WebKitPages.shared.page(tabID) else {
      detach()
      return
    }
    let webView = page.webView
    var placed = false
    if shown !== webView || webView.superview !== self {
      detach()
      webView.frame = bounds
      webView.autoresizingMask = [.width, .height]
      addSubview(webView)
      webView.isHidden = false
      shown = webView
      rememberInlineFrame()
      placed = true
      WebKitPages.shared.pageShown(page)
    }
    // The active page takes the keys when it appears, unless a text field
    // has them, as Chromium's pages do.
    if active && (placed || !wasActive) { page.focus(unlessTyping: true) }
    wasActive = active
  }

  override func setFrameSize(_ newSize: NSSize) {
    super.setFrameSize(newSize)
    shown?.frame = bounds
    rememberInlineFrame()
  }

  override func layout() {
    super.layout()
    rememberInlineFrame()
  }

  private func rememberInlineFrame() {
    guard let shown, shown.superview === self, window != nil, !bounds.isEmpty else { return }
    inlineFrame = convert(bounds, to: nil)
  }

  // GPUI removes this view when the slot stops showing; park the page while
  // the view is still in the window, so the page stays in it.
  override func viewWillMove(toWindow newWindow: NSWindow?) {
    if newWindow !== window { detach() }
    super.viewWillMove(toWindow: newWindow)
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    bind()
  }

  private func detach() {
    if let shown, shown.superview === self {
      WebKitPages.shared.park(shown, inlineFrame: inlineFrame)
    }
    shown = nil
    inlineFrame = nil
  }
}

// Settings › Appearance › Scroll bars. Both WebKit and Chromium use AppKit's
// preferred style. Chromium sends updates to its renderers on the system
// notification below. Adapted from the former ShellSystem.swift and Ardia's
// ThinScrollBars (Apache License 2.0).
private enum PageScrollBars {
  private static var observer: NSObjectProtocol?
  private static var thin = false
  private static var installed = false

  static func followPreference() {
    guard observer == nil else { return }
    observer = NotificationCenter.default.addObserver(
      forName: UserDefaults.didChangeNotification, object: UserDefaults.standard, queue: nil
    ) { _ in DispatchQueue.main.async { apply() } }
    apply()
  }

  private static func apply() {
    let useOverlay = UserDefaults.standard.string(forKey: "MerlinShell.pageScrollBars") == "thin"
    guard useOverlay != thin else { return }
    if !installed {
      let selector = #selector(getter: NSScroller.preferredScrollerStyle)
      guard let method = class_getClassMethod(NSScroller.self, selector) else { return }
      typealias Preferred = @convention(c) (AnyClass, Selector) -> Int
      let system = unsafeBitCast(method_getImplementation(method), to: Preferred.self)
      let preferred: @convention(block) (AnyClass) -> Int = { scroller in
        thin ? NSScroller.Style.overlay.rawValue : system(scroller, selector)
      }
      method_setImplementation(method, imp_implementationWithBlock(preferred))
      installed = true
    }
    thin = useOverlay
    NotificationCenter.default.post(name: NSScroller.preferredScrollerStyleDidChangeNotification, object: nil)
  }
}

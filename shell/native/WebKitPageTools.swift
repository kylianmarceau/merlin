import AppKit
import UniformTypeIdentifiers
import WebKit

/// What the page controls do on a page shown in WebKit, where Chromium's
/// own find, zoom, print and save can't reach.
extension WebKitPage {
  /// False for a command that isn't one of these.
  func runTool(_ command: String) -> Bool {
    switch command {
    case "zoom-in": zoom(to: Self.zoomSteps.first { $0 > webView.pageZoom + 0.001 })
    case "zoom-out": zoom(to: Self.zoomSteps.last { $0 < webView.pageZoom - 0.001 })
    case "zoom-reset": zoom(to: 1)
    case "mute": setMuted(true)
    case "unmute": setMuted(false)
    case "endCapture":
      webView.setCameraCaptureState(.none, completionHandler: nil)
      webView.setMicrophoneCaptureState(.none, completionHandler: nil)
    case "float": toggleFloating()
    case "print": printPage()
    case "save": savePage()
    case "findClose": closeFind()
    // The page controls opened: say what plays now.
    case "look": lookForMedia()
    default: return false
    }
    return true
  }

  // MARK: Zoom

  /// Chromium's own steps.
  private static let zoomSteps: [CGFloat] = [
    0.25, 1 / 3, 0.5, 2 / 3, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4, 5,
  ]

  private func zoom(to size: CGFloat?) {
    guard let size else { return }
    webView.pageZoom = size
    changed()
  }

  // MARK: Sound and video

  private static let muteSelector = NSSelectorFromString("_setPageMuted:")

  /// `_WKMediaAudioMuted`. WebKit has no public way to mute a page.
  private func setMuted(_ on: Bool) {
    guard webView.responds(to: Self.muteSelector) else { return }
    typealias Mute = @convention(c) (AnyObject, Selector, UInt) -> Void
    unsafeBitCast(webView.method(for: Self.muteSelector), to: Mute.self)(webView, Self.muteSelector, on ? 1 : 0)
    muted = on
    changed()
  }

  func lookForMedia() {
    webView.requestMediaPlaybackState { [weak self] state in
      guard let self, !self.isClosed else { return }
      let now = state != .none
      guard now != self.hasMedia else { return }
      self.hasMedia = now
      self.changed()
    }
  }

  private func toggleFloating() {
    isFloating { [weak self] floating in
      guard let self else { return }
      if floating { return self.returnVideo { _ in } }
      self.floatFromButton { [weak self] done in
        if !done { self?.emit("pageError", ["message": "Merlin couldn’t float a video on this page."]) }
      }
    }
  }

  // MARK: Find

  private static let findSelector = NSSelectorFromString("_findString:options:maxCount:")
  private static let hideFindSelector = NSSelectorFromString("_hideFindUI")
  private static let findDelegateSelector = NSSelectorFromString("_setFindDelegate:")
  /// `_WKFindOptions`: any case, round the end, its indicator, every match
  /// lit, and which of them this is.
  private static let findOptions: UInt = 1 | 1 << 4 | 1 << 6 | 1 << 7 | 1 << 9
  private static let findBackwards: UInt = 1 << 3
  private static let findLimit: UInt = 1000

  /// Goes to the next match, or the one before. New words start again from
  /// the match they are on, as they are typed.
  func find(_ text: String, forward: Bool) {
    guard webView.responds(to: Self.findSelector), webView.responds(to: Self.findDelegateSelector) else { return }
    guard !text.isEmpty else {
      hideMatches()
      return found(0, of: 0, for: "")
    }
    _ = webView.perform(Self.findDelegateSelector, with: self)
    let look = { [weak self] in
      guard let self, !self.isClosed, self.sought == text else { return }
      typealias Find = @convention(c) (AnyObject, Selector, NSString, UInt, UInt) -> Void
      unsafeBitCast(self.webView.method(for: Self.findSelector), to: Find.self)(
        self.webView, Self.findSelector, text as NSString,
        forward ? Self.findOptions : Self.findOptions | Self.findBackwards, Self.findLimit)
    }
    guard sought != text else { return look() }
    sought = text
    hideMatches()
    webView.evaluateJavaScript("getSelection()?.rangeCount && getSelection().collapseToStart()", in: nil, in: .defaultClient) { _ in look() }
  }

  private func closeFind() {
    sought = nil
    hideMatches()
  }

  private func hideMatches() {
    if webView.responds(to: Self.hideFindSelector) { _ = webView.perform(Self.hideFindSelector) }
  }

  private func found(_ ordinal: Int, of matches: Int, for text: String) {
    emit("find", ["text": text, "matches": matches, "ordinal": ordinal])
  }

  /// `WKFindDelegatePrivate`. WebKit answers `NSUIntegerMax` past its limit.
  @objc(_webView:didFindMatches:forString:withMatchIndex:)
  func webView(_ webView: WKWebView, didFindMatches matches: UInt, forString text: String, withMatchIndex index: Int) {
    let count = Int(min(matches, Self.findLimit))
    found(min(max(index, 0) + 1, count), of: count, for: text)
  }

  @objc(_webView:didFailToFindString:)
  func webView(_ webView: WKWebView, didFailToFindString text: String) {
    found(0, of: 0, for: text)
  }

  // MARK: Print and save

  private func printPage() {
    guard let window = webView.window else { return }
    let operation = webView.printOperation(with: NSPrintInfo.shared)
    // Without a frame WebKit prints blank pages.
    operation.view?.frame = webView.bounds
    if let title = webView.title, !title.isEmpty { operation.jobTitle = title }
    operation.runModal(for: window, delegate: nil, didRun: nil, contextInfo: nil)
  }

  private func savePage() {
    guard let window = webView.window else { return }
    let panel = NSSavePanel()
    panel.allowedContentTypes = [.webArchive]
    let title = webView.title.flatMap { $0.isEmpty ? nil : $0 } ?? webView.url?.host ?? "Page"
    panel.nameFieldStringValue = title.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
    panel.beginSheetModal(for: window) { [weak self] answer in
      guard answer == .OK, let file = panel.url, let self, !self.isClosed else { return }
      self.webView.createWebArchiveData { [weak self] result in
        do { try result.get().write(to: file, options: .atomic) }
        catch { self?.emit("pageError", ["message": "The page couldn’t be saved. \(error.localizedDescription)"]) }
      }
    }
  }
}

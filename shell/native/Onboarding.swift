import AppKit
import WebKit

// The first-run page has its own ephemeral WebKit view. Browser tabs never
// receive this handler, and the view can only navigate to the bundled page.
public typealias MerlinSetupListener = @convention(c) (UnsafeMutableRawPointer, UnsafePointer<CChar>) -> Void

private final class SetupBridge: NSObject, WKNavigationDelegate, WKScriptMessageHandler {
  let index: URL
  var send: ((String) -> Void)?
  private var ready = false

  init(index: URL, send: @escaping (String) -> Void) {
    self.index = index
    self.send = send
  }

  func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
               decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
    let allowed = !ready && action.targetFrame?.isMainFrame == true && action.request.url?.absoluteURL == index
    decisionHandler(allowed ? .allow : .cancel)
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    guard message.frameInfo.isMainFrame, let web = message.webView, web.url?.absoluteURL == index,
          let body = message.body as? [String: Any], let action = body["action"] as? String else { return }
    switch action {
    case "ready":
      guard !ready else { return }
      ready = true
    case "profiles":
      guard ready, let browser = body["browser"] as? String, browser.utf8.count < 32 else { return }
      DispatchQueue.global(qos: .userInitiated).async { [weak web] in
        var result = SetupImport.describe(browser.lowercased())
        result["browser"] = browser
        let response = result
        DispatchQueue.main.async { [weak web] in
          web?.callAsyncJavaScript("window.onboardingProfiles(result)", arguments: ["result": response], in: nil, in: .page)
        }
      }
      return
    case "finish", "skip":
      guard ready else { return }
    default:
      return
    }
    guard let data = try? JSONSerialization.data(withJSONObject: body), data.count < 32768 else { return }
    send?(String(decoding: data, as: UTF8.self))
  }

  // A missing file, a crashed web process or a script that never started
  // must not strand someone in a blank window.
  func checkLoad() {
    if !ready { fail() }
  }

  private func fail() { send?(#"{"action":"unavailable"}"#) }
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { fail() }
  func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { fail() }
  func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { fail() }
}

@_cdecl("merlin_onboarding_new")
public func merlinOnboardingNew(_ context: UnsafeMutableRawPointer, _ listener: MerlinSetupListener) -> UnsafeMutableRawPointer? {
  guard let folder = Bundle.main.resourceURL?.absoluteURL.appendingPathComponent("Onboarding", isDirectory: true) else { return nil }
  let index = folder.appendingPathComponent("index.html")
  guard FileManager.default.fileExists(atPath: index.path) else { return nil }
  let config = WKWebViewConfiguration()
  config.websiteDataStore = .nonPersistent()
  config.mediaTypesRequiringUserActionForPlayback = []
  config.preferences.javaScriptCanOpenWindowsAutomatically = false
  let bridge = SetupBridge(index: index) { json in json.withCString { listener(context, $0) } }
  config.userContentController.add(bridge, name: "onboarding")
  let web = WKWebView(frame: .zero, configuration: config)
  web.navigationDelegate = bridge
  web.underPageBackgroundColor = .black
  web.loadFileURL(index, allowingReadAccessTo: folder)
  DispatchQueue.main.asyncAfter(deadline: .now() + 15) { [weak bridge] in bridge?.checkLoad() }
  return Unmanaged.passRetained(web).toOpaque()
}

@_cdecl("merlin_onboarding_reply")
public func merlinOnboardingReply(_ view: UnsafeMutableRawPointer, _ json: UnsafePointer<CChar>) {
  let web = Unmanaged<WKWebView>.fromOpaque(view).takeUnretainedValue()
  guard let payload = try? JSONSerialization.jsonObject(with: Data(String(cString: json).utf8)) as? [String: Any] else { return }
  let script = payload["error"] == nil ? "window.onboardingOptions(value)" : "window.onboardingResult(value)"
  web.callAsyncJavaScript(script, arguments: ["value": payload], in: nil, in: .page)
}

@_cdecl("merlin_onboarding_close")
public func merlinOnboardingClose(_ view: UnsafeMutableRawPointer) {
  let web = Unmanaged<WKWebView>.fromOpaque(view).takeRetainedValue()
  (web.navigationDelegate as? SetupBridge)?.send = nil
  web.navigationDelegate = nil
  web.configuration.userContentController.removeScriptMessageHandler(forName: "onboarding")
  web.pauseAllMediaPlayback()
  web.stopLoading()
}

import AppKit
import NaturalLanguage
import WebKit

// Translates pages on this Mac. Mozilla's Bergamot runs as WebAssembly in the
// worker of a page that is never shown, in a WebKit process of its own that
// can reach nothing but the files given to it here: the translator, which is
// in the app, and the models, which are fetched the first time a language is
// translated. What a page says goes no further than that process.
//
// Rust asks for one thing at a time (merlin-macos's translation.rs), and
// hears back as JSON on the main thread.

public typealias MerlinTranslationListener = @convention(c) (UnsafePointer<CChar>) -> Void

final class TranslationHost: NSObject, WKURLSchemeHandler, WKScriptMessageHandler, WKNavigationDelegate {
  static let shared = TranslationHost()
  static let scheme = "merlin-translation"
  var heard: ((String) -> Void)?
  /// The app's part (index.html and what it loads), and the models.
  private var resources: URL?
  private var models: URL?
  private var view: WKWebView?
  /// Asked before its page was there.
  private var waiting: [String]? = []

  func ask(_ message: String, resources: URL, models: URL) {
    self.resources = resources
    self.models = models
    let view = view ?? open()
    if waiting != nil { waiting?.append(message) } else { send(message, to: view) }
  }

  private func open() -> WKWebView {
    let configuration = WKWebViewConfiguration()
    configuration.setURLSchemeHandler(self, forURLScheme: Self.scheme)
    configuration.userContentController.add(self, name: "translation")
    configuration.websiteDataStore = .nonPersistent()
    // It works while it is out of sight, which it always is.
    configuration.preferences.inactiveSchedulingPolicy = .none
    let view = WKWebView(frame: .zero, configuration: configuration)
    view.navigationDelegate = self
    waiting = []
    self.view = view
    view.load(URLRequest(url: URL(string: "\(Self.scheme)://host/index.html")!))
    return view
  }

  /// Gives back its memory, a few hundred megabytes with two models.
  func close() {
    view?.configuration.userContentController.removeAllScriptMessageHandlers()
    view?.navigationDelegate = nil
    view = nil
    waiting = []
  }

  private func send(_ message: String, to view: WKWebView) {
    view.callAsyncJavaScript("ask(JSON.parse(message))", arguments: ["message": message], in: nil, in: .page)
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    let asked = waiting ?? []
    waiting = nil
    for message in asked { send(message, to: webView) }
  }

  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    close()
    heard?(#"{"error":"The translator stopped"}"#)
  }

  /// It never goes anywhere else.
  func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
               decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
    decisionHandler(action.request.url?.scheme == Self.scheme ? .allow : .cancel)
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    if let body = message.body as? String { heard?(body) }
  }

  // MARK: Its files

  /// `/name` is in the app, `/models/<languages>/<file>` among the models.
  private func file(_ url: URL?) -> URL? {
    guard let parts = url?.pathComponents.dropFirst(), !parts.isEmpty, !parts.contains("..") else { return nil }
    if parts.first == "models" { return models.map { parts.dropFirst().reduce($0) { $0.appendingPathComponent($1) } } }
    return parts.count == 1 ? resources?.appendingPathComponent(parts.first!) : nil
  }

  func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
    guard let url = task.request.url, let file = file(url),
          let data = try? Data(contentsOf: file, options: .mappedIfSafe) else {
      return task.didFailWithError(URLError(.fileDoesNotExist))
    }
    let types = ["html": "text/html", "js": "text/javascript", "wasm": "application/wasm"]
    let headers = ["Content-Type": types[file.pathExtension] ?? "application/octet-stream", "Content-Length": String(data.count)]
    guard let head = HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: headers) else { return }
    task.didReceive(head)
    task.didReceive(data)
    task.didFinish()
  }

  func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

/// Fetches a language's files. Nothing about the page or the person goes with
/// the request: no cookies, no cache, and not even which app asks.
final class TranslationFetch: NSObject, URLSessionDownloadDelegate {
  static let shared = TranslationFetch()
  var heard: ((String) -> Void)?
  private struct Job { let id: String; let to: URL }
  private var jobs: [Int: Job] = [:]
  private lazy var session: URLSession = {
    let configuration = URLSessionConfiguration.ephemeral
    configuration.httpCookieStorage = nil
    configuration.urlCache = nil
    configuration.httpAdditionalHeaders = ["User-Agent": "Mozilla/5.0"]
    configuration.timeoutIntervalForRequest = 30
    return URLSession(configuration: configuration, delegate: self, delegateQueue: .main)
  }()

  func get(_ id: String, from url: URL, to file: URL) {
    let task = session.downloadTask(with: url)
    jobs[task.taskIdentifier] = Job(id: id, to: file)
    task.resume()
  }

  func stop() {
    jobs = [:]
    session.getAllTasks { tasks in tasks.forEach { $0.cancel() } }
  }

  private func say(_ body: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: body) else { return }
    heard?(String(decoding: data, as: UTF8.self))
  }

  func urlSession(_ session: URLSession, downloadTask task: URLSessionDownloadTask, didWriteData written: Int64,
                  totalBytesWritten got: Int64, totalBytesExpectedToWrite total: Int64) {
    if let job = jobs[task.taskIdentifier] { say(["fetch": job.id, "got": got]) }
  }

  func urlSession(_ session: URLSession, downloadTask task: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
    guard let job = jobs.removeValue(forKey: task.taskIdentifier) else { return }
    let status = (task.response as? HTTPURLResponse)?.statusCode ?? 0
    guard status == 200 else { return say(["fetch": job.id, "status": status]) }
    do {
      let files = FileManager.default
      try files.createDirectory(at: job.to.deletingLastPathComponent(), withIntermediateDirectories: true)
      try? files.removeItem(at: job.to)
      try files.moveItem(at: location, to: job.to)
      say(["fetch": job.id, "status": status])
    } catch {
      say(["fetch": job.id, "status": 0])
    }
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    if let job = jobs.removeValue(forKey: task.taskIdentifier) { say(["fetch": job.id, "status": 0]) }
  }
}

private func string(_ text: UnsafePointer<CChar>?) -> String { text.map { String(cString: $0) } ?? "" }

@_cdecl("merlin_translation_listen")
public func merlinTranslationListen(_ listener: MerlinTranslationListener?) {
  let heard = listener.map { listener in { (json: String) in json.withCString { listener($0) } } }
  TranslationHost.shared.heard = heard
  TranslationFetch.shared.heard = heard
}

/// Asks the translator (resources/Translation/worker.js), starting it first
/// when it isn't running.
@_cdecl("merlin_translation_ask")
public func merlinTranslationAsk(_ message: UnsafePointer<CChar>?, _ resources: UnsafePointer<CChar>?,
                                 _ models: UnsafePointer<CChar>?) {
  TranslationHost.shared.ask(string(message), resources: URL(fileURLWithPath: string(resources), isDirectory: true),
                             models: URL(fileURLWithPath: string(models), isDirectory: true))
}

@_cdecl("merlin_translation_close")
public func merlinTranslationClose() { TranslationHost.shared.close() }

@_cdecl("merlin_translation_fetch")
public func merlinTranslationFetch(_ id: UnsafePointer<CChar>?, _ url: UnsafePointer<CChar>?, _ file: UnsafePointer<CChar>?) {
  guard let url = URL(string: string(url)) else { return }
  TranslationFetch.shared.get(string(id), from: url, to: URL(fileURLWithPath: string(file)))
}

@_cdecl("merlin_translation_fetch_stop")
public func merlinTranslationFetchStop() { TranslationFetch.shared.stop() }

/// The language `text` reads as, written to `code` ("de"), and how sure macOS
/// is of it, from 0 to 1.
@_cdecl("merlin_translation_language")
public func merlinTranslationLanguage(_ text: UnsafePointer<CChar>?, _ code: UnsafeMutablePointer<CChar>?, _ room: Int) -> Double {
  let recognizer = NLLanguageRecognizer()
  recognizer.processString(string(text))
  guard let code, let (language, sure) = recognizer.languageHypotheses(withMaximum: 1).first,
        language.rawValue.utf8.count < room else { return 0 }
  strlcpy(code, language.rawValue, room)
  return sure
}

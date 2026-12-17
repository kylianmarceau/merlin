import Foundation

/// One bounded set of HTTP caches per Space. The page's host owns its icon,
/// even when the image is served by a CDN. WebKit and private sessions never
/// use the application's shared URL cache.
final class WebKitIconCache {
  private let root: URL?
  private let capacity = 16
  private var fetchers: [String: IconFetcher] = [:]
  private var lastUsed: [String: Date] = [:]

  init(root: URL?) {
    self.root = root
    guard let root else { return }
    let folders = (try? FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: [.contentModificationDateKey],
                                                                options: [.skipsHiddenFiles])) ?? []
    for folder in folders {
      let host = folder.lastPathComponent
      guard Self.canCache(host) else { continue }
      lastUsed[host] = (try? folder.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
    }
  }

  private static func canCache(_ host: String) -> Bool {
    !host.isEmpty && host != "." && host != ".." && host.utf8.count <= 253 &&
      host.utf8.allSatisfy { (97...122).contains($0) || (48...57).contains($0) || [45, 46, 58, 91, 93].contains($0) }
  }

  private func folder(_ host: String) -> URL? { root?.appendingPathComponent(host, isDirectory: true) }

  func fetch(_ url: URL, owner: String, completion: @escaping (String?) -> Void) -> URLSessionTask {
    let host = owner.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
    guard Self.canCache(host) else {
      let one = IconFetcher(cache: nil)
      return one.fetch(url) { result in one.invalidate(); completion(result) }
    }
    let fetcher: IconFetcher
    if let existing = fetchers[host] {
      fetcher = existing
    } else {
      if lastUsed[host] == nil {
        while lastUsed.count >= capacity, let oldest = lastUsed.min(by: { $0.value < $1.value })?.key {
          drop(oldest)
        }
      }
      let directory = folder(host)
      if let directory {
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try? FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: directory.path)
      }
      fetcher = IconFetcher(cache: directory)
      fetchers[host] = fetcher
    }
    lastUsed[host] = Date()
    return fetcher.fetch(url, completion: completion)
  }

  private func drop(_ host: String) {
    fetchers.removeValue(forKey: host)?.invalidate()
    lastUsed[host] = nil
    if let dir = folder(host) { try? FileManager.default.removeItem(at: dir) }
  }

  func clear(since: Double, site: String?) {
    for host in Array(lastUsed.keys) {
      if let site, site != host && !host.hasSuffix("." + site) { continue }
      if site != nil || since <= 0 { drop(host) }
      else if let fetcher = fetchers[host] { fetcher.clearCache(since: since) }
      else if let directory = folder(host) {
        IconFetcher.httpCache(directory).removeCachedResponses(since: Date(timeIntervalSince1970: since))
      }
    }
  }

  func invalidate() {
    for fetcher in fetchers.values { fetcher.invalidate() }
    fetchers.removeAll()
  }
}

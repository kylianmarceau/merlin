import AppKit
import Compression
import Foundation
import SQLite3

/// Read only the browser data a person selected. Databases are read from a
/// temporary clone, so a browser that is still open (and holds its locks)
/// doesn't block the import. Credential import stays in Chromium's password
/// manager, which owns the file picker and authentication.
enum SetupImport {
  private enum Family { case chromium, firefox, safari }
  private struct Source {
    let name: String
    let path: String
    let family: Family
  }
  private struct Profile {
    let id: String
    let name: String
    let directory: URL
    let used: Date
  }
  struct ImportFailure: LocalizedError {
    let errorDescription: String?
    /// macOS privacy protection refused the read; Full Disk Access lifts it.
    let access: Bool
    init(_ message: String, access: Bool = false) {
      errorDescription = message
      self.access = access
    }
  }
  private static let sources: [String: Source] = [
    "arc": Source(name: "Arc", path: "Application Support/Arc/User Data", family: .chromium),
    "dia": Source(name: "Dia", path: "Application Support/Dia/User Data", family: .chromium),
    "chrome": Source(name: "Chrome", path: "Application Support/Google/Chrome", family: .chromium),
    "brave": Source(name: "Brave", path: "Application Support/BraveSoftware/Brave-Browser", family: .chromium),
    "edge": Source(name: "Edge", path: "Application Support/Microsoft Edge", family: .chromium),
    "helium": Source(name: "Helium", path: "Application Support/net.imput.helium", family: .chromium),
    "firefox": Source(name: "Firefox", path: "Application Support/Firefox", family: .firefox),
    "zen": Source(name: "Zen", path: "Application Support/zen", family: .firefox),
    "safari": Source(name: "Safari", path: "Safari", family: .safari),
  ]
  /// Folders the source's top-level bookmark roots become, under "Imported from …".
  static let barFolder = "Bookmarks Bar"
  private static let window = 90.0 * 86400
  private static let historyLimit = 10000
  private static let batchSize = 20

  static let library = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library")

  /// Browsers whose data folder exists on this Mac, installed or not.
  static func available(library: URL = library) -> [String] {
    sources.keys.sorted().filter { id in
      var folder: ObjCBool = false
      let root = library.appendingPathComponent(sources[id]!.path)
      return FileManager.default.fileExists(atPath: root.path, isDirectory: &folder) && folder.boolValue
    }
  }

  static func list(_ browser: String, library: URL = library) throws -> [[String: String]] {
    guard let source = sources[browser] else { return [] }
    do {
      return try profiles(source, library: library).map { ["id": $0.id, "name": $0.name] }
    } catch {
      throw failure(error, missing: "Merlin couldn’t find \(source.name) data on this Mac.")
    }
  }

  /// The profiles, or why there are none, for the setup assistant.
  static func describe(_ browser: String, library: URL = library) -> [String: Any] {
    do {
      return ["profiles": try list(browser, library: library)]
    } catch {
      let reason = failure(error, missing: "")
      return ["profiles": [[String: String]](), "error": reason.errorDescription ?? "", "access": reason.access]
    }
  }

  /// Privacy & Security › Full Disk Access, where a person can let Merlin read Safari's data.
  static func openAccessSettings() -> Bool {
    guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles") else { return false }
    return NSWorkspace.shared.open(url)
  }

  private static func dictionary(_ url: URL, plist: Bool = false) throws -> [String: Any] {
    let data = try Data(contentsOf: url, options: .mappedIfSafe)
    let object = try plist
      ? PropertyListSerialization.propertyList(from: data, format: nil)
      : JSONSerialization.jsonObject(with: data)
    guard let result = object as? [String: Any] else { throw ImportFailure("The source file has an unexpected format.") }
    return result
  }

  private static func modified(_ url: URL) -> Date {
    (try? url.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
  }

  private static func profiles(_ source: Source, library: URL) throws -> [Profile] {
    let root = library.appendingPathComponent(source.path)
    let manager = FileManager.default
    switch source.family {
    case .safari:
      // Reading the folder surfaces macOS's privacy refusal before anything is selected.
      _ = try manager.contentsOfDirectory(atPath: root.path)
      return [Profile(id: "default", name: "Safari", directory: root, used: .distantPast)]
    case .chromium:
      let names = try manager.contentsOfDirectory(atPath: root.path)
      let state = try? dictionary(root.appendingPathComponent("Local State"))
      let profile = state?["profile"] as? [String: Any]
      let metadata = profile?["info_cache"] as? [String: [String: Any]] ?? [:]
      let lastUsed = profile?["last_used"] as? String
      let found = names.compactMap { name -> Profile? in
        guard !["System Profile", "Guest Profile"].contains(name), metadata.isEmpty || metadata[name] != nil else { return nil }
        let directory = root.appendingPathComponent(name)
        let files = (try? manager.contentsOfDirectory(atPath: directory.path)) ?? []
        guard files.contains("Bookmarks") || files.contains("History") || files.contains("Preferences") else { return nil }
        let used = max(modified(directory.appendingPathComponent("History")), modified(directory.appendingPathComponent("Preferences")))
        return Profile(id: name, name: metadata[name]?["name"] as? String ?? name, directory: directory, used: used)
      }
      return found.sorted { a, b in
        if (a.id == lastUsed) != (b.id == lastUsed) { return a.id == lastUsed }
        return a.used > b.used
      }
    case .firefox:
      let ini = try String(contentsOf: root.appendingPathComponent("profiles.ini"), encoding: .utf8)
      let found = ini.components(separatedBy: "[Profile").dropFirst().compactMap { section -> Profile? in
        var fields = [String: String]()
        for line in section.components(separatedBy: .newlines).dropFirst() {
          if line.hasPrefix("[") { break }
          let pair = line.split(separator: "=", maxSplits: 1)
          if pair.count == 2 { fields[String(pair[0])] = String(pair[1]) }
        }
        guard let path = fields["Path"] else { return nil }
        let directory = fields["IsRelative"] == "0" ? URL(fileURLWithPath: path) : root.appendingPathComponent(path)
        // A profile that was never opened has no places database and nothing to bring.
        let places = directory.appendingPathComponent("places.sqlite")
        guard manager.fileExists(atPath: places.path) else { return nil }
        return Profile(id: path, name: fields["Name"] ?? directory.lastPathComponent, directory: directory, used: modified(places))
      }
      return found.sorted { $0.used > $1.used }
    }
  }

  static func run(window: String, browser: String, profile: String, categories: [String],
                  library: URL = library, send: (String, String) -> String = sendBatch) -> [[String: Any]] {
    let directory: URL
    let source: Source
    do {
      guard let found = sources[browser] else { throw ImportFailure("Choose a source browser.") }
      source = found
      guard let selected = try profiles(source, library: library).first(where: { $0.id == profile }) else {
        throw ImportFailure("The source profile is no longer available.")
      }
      directory = selected.directory
    } catch {
      let reason = failure(error, missing: "Merlin couldn’t find this browser’s data on this Mac.")
      return categories.map { ["category": $0, "count": 0, "error": reason.errorDescription ?? "", "access": reason.access] }
    }

    return categories.map { category in
      var count = 0
      var batch = [[String: Any]]()
      func writeBatch() throws {
        guard !batch.isEmpty else { return }
        let data = try JSONSerialization.data(withJSONObject: ["category": category, "entries": batch])
        let args = String(decoding: data, as: UTF8.self)
        let response = send(window, args)
        let result = try JSONSerialization.jsonObject(with: Data(response.utf8)) as? [String: Any]
        guard let added = result?["value"] as? Int, result?["ok"] as? Bool == true else {
          throw ImportFailure(result?["error"] as? String ?? "Merlin could not save this batch.")
        }
        count += added
        batch.removeAll(keepingCapacity: true)
      }

      do {
        let rows: [[String: Any]]
        switch category {
        case "bookmarks": rows = try bookmarks(directory, source, browser: browser)
        case "history": rows = try history(directory, source.family)
        case "tabs":
          if browser == "arc", let sidebar = try? arcTabs(directory), !sidebar.isEmpty { rows = sidebar }
          else { rows = try tabs(directory, source.family) }
        default: throw ImportFailure("This category uses the native file importer.")
        }
        for row in rows {
          batch.append(row)
          if batch.count == batchSize { try writeBatch() }
        }
        try writeBatch()
        return ["category": category, "count": count, "found": rows.count, "skipped": rows.count - count]
      } catch {
        let reason = failure(error, missing: missing(category, source))
        // Nothing to read is an empty category, not a failure.
        if !reason.access, reason.errorDescription == missing(category, source), count == 0 {
          return ["category": category, "count": 0, "found": 0, "skipped": 0]
        }
        return ["category": category, "count": count, "error": reason.errorDescription ?? "", "access": reason.access]
      }
    }
  }

  private static func missing(_ category: String, _ source: Source) -> String {
    "No \(category == "tabs" ? "saved tabs" : category) in this \(source.name) profile."
  }

  /// Turns a file error into words a person can act on, and marks macOS privacy refusals.
  private static func failure(_ error: Error, missing: String) -> ImportFailure {
    if let failure = error as? ImportFailure { return failure }
    let error = error as NSError
    let underlying = error.userInfo[NSUnderlyingErrorKey] as? NSError
    let posix = error.domain == NSPOSIXErrorDomain ? error.code
      : underlying?.domain == NSPOSIXErrorDomain ? underlying?.code ?? 0 : 0
    if (error.domain == NSCocoaErrorDomain && error.code == NSFileReadNoPermissionError)
      || posix == Int(EPERM) || posix == Int(EACCES) {
      return ImportFailure("macOS is keeping Merlin from reading this browser’s data.", access: true)
    }
    if (error.domain == NSCocoaErrorDomain && [NSFileReadNoSuchFileError, NSFileNoSuchFileError].contains(error.code))
      || posix == Int(ENOENT), !missing.isEmpty {
      return ImportFailure(missing)
    }
    return ImportFailure("Merlin couldn’t read this data. Quit the browser and try again.")
  }

  private static func sendBatch(_ window: String, _ args: String) -> String {
    DispatchQueue.main.sync {
      MerlinEngineBridge.callWindow(window, method: "setup.importBatch", arguments: args)
    }
  }

  private static func webURL(_ candidate: String?) -> String? {
    guard let candidate, candidate.utf8.count <= 4096,
      let parsed = URLComponents(string: candidate), parsed.host != nil,
      ["https", "http"].contains(parsed.scheme?.lowercased() ?? "") else { return nil }
    return candidate
  }

  // MARK: Bookmarks

  private static func bookmarks(_ directory: URL, _ source: Source, browser: String) throws -> [[String: Any]] {
    let top = ["Imported from " + source.name]
    switch source.family {
    case .firefox:
      var children = [Int64: [(id: Int64, title: String, url: String, folder: Bool, guid: String)]]()
      try query(directory.appendingPathComponent("places.sqlite"), [
        """
        SELECT b.id, b.parent, COALESCE(b.title,''), COALESCE(p.url,''), b.type, COALESCE(b.guid,'')
        FROM moz_bookmarks b LEFT JOIN moz_places p ON b.fk=p.id
        WHERE b.type IN (1,2) ORDER BY b.parent,b.position
        """,
      ]) { row in
        children[sqlite3_column_int64(row, 1), default: []].append(
          (sqlite3_column_int64(row, 0), column(row, 2), column(row, 3), sqlite3_column_int(row, 4) == 2, column(row, 5)))
      }
      // Firefox's roots by their fixed GUIDs; tags repeat bookmarks by tag and are skipped.
      let roots = ["toolbar_____": [barFolder], "menu________": ["Bookmarks Menu"],
                   "unfiled_____": [], "mobile______": ["Mobile Bookmarks"]]
      var result = [[String: Any]]()
      func walk(_ parent: Int64, folders: [String]) {
        guard folders.count < 14 else { return }
        for child in children[parent] ?? [] {
          if child.folder {
            if child.guid == "tags________" { continue }
            if child.guid == "root________" { walk(child.id, folders: folders); continue }
            if let mapped = roots[child.guid] { walk(child.id, folders: folders + mapped); continue }
            walk(child.id, folders: child.title.isEmpty ? folders : folders + [child.title])
          } else if let url = webURL(child.url) {
            result.append(bookmark(url, child.title, folders))
          }
        }
      }
      walk(0, folders: top)
      return result
    case .safari:
      let document = try dictionary(directory.appendingPathComponent("Bookmarks.plist"), plist: true)
      var result = [[String: Any]]()
      func walk(_ node: [String: Any], folders: [String], depth: Int) {
        guard depth < 14 else { return }
        let title = (node["URIDictionary"] as? [String: Any])?["title"] as? String ?? node["Title"] as? String ?? ""
        if let url = webURL(node["URLString"] as? String) { result.append(bookmark(url, title, folders)) }
        for child in node["Children"] as? [[String: Any]] ?? [] {
          let name = child["Title"] as? String ?? ""
          let nested: [String]
          if depth == 0, name == "BookmarksBar" { nested = folders + [barFolder] }
          else if depth == 0, name == "BookmarksMenu" { nested = folders + ["Bookmarks Menu"] }
          else if depth == 0, name == "com.apple.ReadingList" { nested = folders + ["Reading List"] }
          else if child["WebBookmarkType"] as? String == "WebBookmarkTypeList" || child["Children"] != nil {
            nested = name.isEmpty ? folders : folders + [name]
          } else { nested = folders }
          if child["Children"] != nil { walk(child, folders: nested, depth: depth + 1) }
          else if let url = webURL(child["URLString"] as? String) {
            let leaf = (child["URIDictionary"] as? [String: Any])?["title"] as? String ?? name
            result.append(bookmark(url, leaf, folders))
          }
        }
      }
      walk(document, folders: top, depth: 0)
      return result
    case .chromium:
      var result = [[String: Any]]()
      let file = directory.appendingPathComponent("Bookmarks")
      if FileManager.default.fileExists(atPath: file.path) || browser != "arc" {
        let document = try dictionary(file)
        func walk(_ node: [String: Any], folders: [String], depth: Int) {
          guard depth < 14 else { return }
          if let url = webURL(node["url"] as? String) {
            result.append(bookmark(url, node["name"] as? String ?? "", folders))
          }
          for child in node["children"] as? [[String: Any]] ?? [] {
            let name = child["name"] as? String ?? ""
            walk(child, folders: child["type"] as? String == "folder" && !name.isEmpty ? folders + [name] : folders, depth: depth + 1)
          }
        }
        let roots = document["roots"] as? [String: Any] ?? [:]
        for (key, folder) in [("bookmark_bar", [barFolder]), ("other", []), ("synced", ["Mobile Bookmarks"])] {
          if let root = roots[key] as? [String: Any] { walk(root, folders: top + folder, depth: 0) }
        }
      }
      // Arc keeps its sidebar's pinned tabs and folders outside Chromium's bookmarks.
      if browser == "arc", let pinned = try? arcSidebar(directory).pinned { result += pinned }
      return result
    }
  }

  private static func bookmark(_ url: String, _ title: String, _ folders: [String]) -> [String: Any] {
    ["url": url, "title": String(title.prefix(160)), "folders": folders.map { String($0.prefix(48)) }]
  }

  // MARK: History

  private static func history(_ directory: URL, _ family: Family) throws -> [[String: Any]] {
    let now = Date().timeIntervalSince1970
    let since = now - window
    let name: String
    let statements: [String]
    switch family {
    case .chromium:
      name = "History"
      let bound = Int64((since + 11644473600) * 1000000)
      let select = "SELECT url, title, last_visit_time / 1000000.0 - 11644473600, visit_count FROM urls WHERE last_visit_time > \(bound)"
      let order = " ORDER BY last_visit_time DESC LIMIT \(historyLimit)"
      statements = [select + " AND hidden = 0" + order, select + order]
    case .firefox:
      name = "places.sqlite"
      statements = ["""
        SELECT url, title, last_visit_date / 1000000.0, visit_count FROM moz_places
        WHERE last_visit_date > \(Int64(since * 1000000)) AND hidden = 0
        ORDER BY last_visit_date DESC LIMIT \(historyLimit)
        """, """
        SELECT url, title, last_visit_date / 1000000.0, visit_count FROM moz_places
        WHERE last_visit_date > \(Int64(since * 1000000)) ORDER BY last_visit_date DESC LIMIT \(historyLimit)
        """]
    case .safari:
      name = "History.db"
      statements = ["""
        SELECT i.url, v.title, v.visit_time + 978307200, i.visit_count FROM history_items i
        JOIN history_visits v ON v.id=(SELECT id FROM history_visits WHERE history_item=i.id ORDER BY visit_time DESC LIMIT 1)
        WHERE v.visit_time > \(Int64(since - 978307200))
        ORDER BY v.visit_time DESC LIMIT \(historyLimit)
        """]
    }
    var result = [[String: Any]]()
    try query(directory.appendingPathComponent(name), statements) { row in
      guard let url = webURL(column(row, 0)) else { return }
      let time = sqlite3_column_double(row, 2)
      guard time > since, time < now + 86400 else { return }
      result.append(["url": url, "title": String(column(row, 1).prefix(160)),
                     "time": time, "visits": max(1, Int(sqlite3_column_int(row, 3)))])
    }
    return result
  }

  /// Runs the first statement the database accepts, against a clone of the
  /// file and its journal, so the source browser's exclusive lock can't block it.
  private static func query(_ file: URL, _ statements: [String], row: (OpaquePointer) -> Void) throws {
    let manager = FileManager.default
    let folder = manager.temporaryDirectory.appendingPathComponent("merlin-import-" + UUID().uuidString)
    try manager.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? manager.removeItem(at: folder) }
    let copy = folder.appendingPathComponent(file.lastPathComponent)
    try manager.copyItem(at: file, to: copy)
    for suffix in ["-wal", "-journal"] where manager.fileExists(atPath: file.path + suffix) {
      try? manager.copyItem(atPath: file.path + suffix, toPath: copy.path + suffix)
    }
    var database: OpaquePointer?
    defer { sqlite3_close(database) }
    guard sqlite3_open_v2(copy.path, &database, SQLITE_OPEN_READWRITE | SQLITE_OPEN_PRIVATECACHE, nil) == SQLITE_OK else {
      throw ImportFailure("Merlin couldn’t open \(file.lastPathComponent). Quit the browser and try again.")
    }
    var statement: OpaquePointer?
    defer { sqlite3_finalize(statement) }
    for sql in statements {
      if sqlite3_prepare_v2(database, sql, -1, &statement, nil) == SQLITE_OK, statement != nil { break }
      sqlite3_finalize(statement)
      statement = nil
    }
    guard let statement else { throw ImportFailure("This version of the browser stores its data in a format Merlin can’t read yet.") }
    var status = sqlite3_step(statement)
    while status == SQLITE_ROW {
      row(statement)
      status = sqlite3_step(statement)
    }
    guard status == SQLITE_DONE else { throw ImportFailure("Reading the browser’s data was interrupted. Try again.") }
  }

  private static func column(_ row: OpaquePointer, _ index: Int32) -> String {
    sqlite3_column_text(row, index).map { String(cString: $0) } ?? ""
  }

  // MARK: Arc

  /// Arc's sidebar: Favorites and each space's Today tabs become tabs, its
  /// pinned tabs and folders become bookmarks. The archive stores lists as
  /// alternating identifiers and objects, so every list is filtered by type.
  private static func arcSidebar(_ directory: URL) throws -> (tabs: [[String: Any]], pinned: [[String: Any]]) {
    let file = directory.deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("StorableSidebar.json")
    let archive = try dictionary(file)
    typealias Item = [String: Any]
    let containers = ((archive["sidebar"] as? Item)?["containers"] as? [Any] ?? []).compactMap { $0 as? Item }
    guard let sidebar = containers.first(where: { $0["spaces"] != nil && $0["items"] != nil }) else {
      throw ImportFailure("Arc’s sidebar couldn’t be read.")
    }
    var children = [String: [Item]]()
    for case let item as Item in sidebar["items"] as? [Any] ?? [] {
      if let parent = item["parentID"] as? String { children[parent, default: []].append(item) }
    }
    func profileName(_ descriptor: Any?) -> String {
      let custom = (descriptor as? Item)?["custom"] as? Item
      return (custom?["_0"] as? Item)?["directoryBasename"] as? String ?? "Default"
    }
    func pairs(_ value: Any?) -> [(Any, Any)] {
      let list = value as? [Any] ?? []
      return stride(from: 0, to: list.count - 1, by: 2).map { (list[$0], list[$0 + 1]) }
    }
    var visited = Set<String>()
    func collect(_ root: String, folders: [String], depth: Int = 0, into rows: inout [(url: String, title: String, folders: [String])]) {
      guard depth < 14, visited.insert(root).inserted else { return }
      for item in children[root] ?? [] {
        let tab = (item["data"] as? Item)?["tab"] as? Item
        if let url = webURL(tab?["savedURL"] as? String) {
          let title = item["title"] as? String ?? tab?["savedTitle"] as? String ?? ""
          rows.append((url, title, folders))
        }
        guard let id = item["id"] as? String else { continue }
        let isFolder = (item["data"] as? Item)?["list"] != nil
        let name = item["title"] as? String ?? ""
        collect(id, folders: isFolder && !name.isEmpty ? folders + [name] : folders, depth: depth + 1, into: &rows)
      }
    }
    let profile = directory.lastPathComponent
    var tabs = [[String: Any]]()
    var pinned = [[String: Any]]()
    for (descriptor, id) in pairs(sidebar["topAppsContainerIDs"]) where profileName(descriptor) == profile {
      var rows = [(url: String, title: String, folders: [String])]()
      if let root = id as? String { collect(root, folders: [], into: &rows) }
      tabs += rows.map { ["url": $0.url, "pinned": true] }
    }
    let spaces = (sidebar["spaces"] as? [Any] ?? []).compactMap { $0 as? Item }.filter { profileName($0["profile"]) == profile }
    for (index, space) in spaces.enumerated() {
      let named = (space["title"] as? String).flatMap { $0.isEmpty ? nil : $0 }
      let spaceFolder = spaces.count > 1 ? [named ?? "Space \(index + 1)"] : []
      for (key, id) in pairs(space["containerIDs"]) + pairs(space["newContainerIDs"]) {
        let role = key as? String ?? (key as? Item)?.keys.first
        guard let root = id as? String, role == "pinned" || role == "unpinned" else { continue }
        var rows = [(url: String, title: String, folders: [String])]()
        collect(root, folders: [], into: &rows)
        if role == "pinned" {
          pinned += rows.map { bookmark($0.url, $0.title, ["Imported from Arc", barFolder] + spaceFolder + $0.folders) }
        } else {
          tabs += rows.map { ["url": $0.url, "pinned": false] }
        }
      }
    }
    return (tabs, pinned)
  }

  private static func arcTabs(_ directory: URL) throws -> [[String: Any]] {
    try arcSidebar(directory).tabs
  }

  // MARK: Tabs

  private static func tabs(_ directory: URL, _ family: Family) throws -> [[String: Any]] {
    switch family {
    case .safari:
      let container = directory.deletingLastPathComponent()
        .appendingPathComponent("Containers/com.apple.Safari/Data/Library/Safari")
      var refused: Error?
      for folder in [container, directory] {
        do {
          let snapshot = try dictionary(folder.appendingPathComponent("LastSession.plist"), plist: true)
          return (snapshot["SessionWindows"] as? [[String: Any]] ?? []).flatMap { window in
            (window["TabStates"] as? [[String: Any]] ?? []).compactMap { item in
              webURL(item["TabURL"] as? String).map { ["url": $0, "pinned": false] }
            }
          }
        } catch {
          if failure(error, missing: "").access { refused = error }
        }
      }
      // Safari 15 and later keep open tabs and tab groups in SafariTabs.db.
      let database = container.appendingPathComponent("SafariTabs.db")
      if FileManager.default.fileExists(atPath: database.path) || refused == nil {
        do {
          var result = [[String: Any]]()
          try query(database, [
            "SELECT url FROM bookmarks WHERE type = 0 AND deleted = 0 AND url LIKE 'http%' ORDER BY parent, order_index",
            "SELECT url FROM bookmarks WHERE url LIKE 'http%'",
          ]) { row in
            if let url = webURL(column(row, 0)) { result.append(["url": url, "pinned": false]) }
          }
          return result
        } catch {
          if failure(error, missing: "").access { refused = error }
        }
      }
      if let refused { throw refused }
      throw ImportFailure("No saved Safari session. Open Safari once, then try again.")
    case .firefox:
      for file in ["sessionstore.jsonlz4", "sessionstore-backups/recovery.jsonlz4", "sessionstore-backups/recovery.baklz4"] {
        guard let data = try? Data(contentsOf: directory.appendingPathComponent(file)),
          let decoded = try? firefoxSession(data) else { continue }
        return (decoded["windows"] as? [[String: Any]] ?? []).flatMap { window in
          (window["tabs"] as? [[String: Any]] ?? []).compactMap { tab in
            let entries = tab["entries"] as? [[String: Any]] ?? []
            let current = (tab["index"] as? Int ?? entries.count) - 1
            guard entries.indices.contains(current), let url = webURL(entries[current]["url"] as? String) else { return nil }
            return ["url": url, "pinned": tab["pinned"] as? Bool ?? false]
          }
        }
      }
      throw ImportFailure("No readable saved session. Quit the browser and try again.")
    case .chromium:
      let folder = directory.appendingPathComponent("Sessions")
      let names = ((try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? [])
        .filter { $0.hasPrefix("Session_") }.sorted(by: >)
      let files = names.map { folder.appendingPathComponent($0) }
        + ["Current Session", "Last Session"].map { directory.appendingPathComponent($0) }
      for file in files {
        if let data = try? Data(contentsOf: file, options: .mappedIfSafe),
          let rows = chromiumSession(data) { return rows }
      }
      throw ImportFailure("No readable session. If the browser encrypts its tabs, bookmark them there first.")
    }
  }

  private static func firefoxSession(_ data: Data) throws -> [String: Any] {
    guard data.count > 12, data.prefix(8) == Data("mozLz40\0".utf8) else { throw ImportFailure("Unknown session format.") }
    let size = Int(data.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: 8, as: UInt32.self).littleEndian })
    guard size > 0, size <= 64 * 1024 * 1024 else { throw ImportFailure("The session is too large to read.") }
    var decoded = Data(count: size)
    let written = decoded.withUnsafeMutableBytes { destination in
      data.withUnsafeBytes { bytes in
        compression_decode_buffer(destination.bindMemory(to: UInt8.self).baseAddress!, size,
          bytes.bindMemory(to: UInt8.self).baseAddress! + 12, data.count - 12, nil, COMPRESSION_LZ4_RAW)
      }
    }
    guard written == size, let object = try JSONSerialization.jsonObject(with: decoded) as? [String: Any] else {
      throw ImportFailure("The saved session could not be decoded.")
    }
    return object
  }

  private struct SessionTab {
    var window = 0
    var position = 0
    var current = 0
    var pinned = false
    var navigations = [Int: String]()
  }

  // Read the public Chromium SNSS session record layout. Encrypted sessions use
  // the source browser's export rather than sharing a key between applications.
  private static func chromiumSession(_ data: Data) -> [[String: Any]]? {
    data.withUnsafeBytes { bytes in
      func number<T: FixedWidthInteger>(_ type: T.Type, at offset: Int) -> Int {
        Int(clamping: bytes.loadUnaligned(fromByteOffset: offset, as: type).littleEndian)
      }
      guard bytes.count >= 8, number(UInt32.self, at: 0) == 0x53534e53 else { return nil }
      let version = number(UInt32.self, at: 4)
      guard version == 1 || version == 3 else { return nil }
      var tabs = [Int: SessionTab]()
      var closedWindows = Set<Int>()
      var complete = version == 1
      var offset = 8
      while offset + 3 <= bytes.count {
        let size = number(UInt16.self, at: offset)
        offset += 2
        guard size > 0, offset + size <= bytes.count else { break }
        let command = bytes[offset]
        let start = offset + 1
        offset += size
        if command == 255 && size == 1 { complete = true }
        guard size >= 5 else { continue }
        let first = number(Int32.self, at: start)
        switch command {
        case 0 where size >= 9:
          tabs[number(Int32.self, at: start + 4), default: SessionTab()].window = first
        case 2 where size >= 9:
          tabs[first, default: SessionTab()].position = number(Int32.self, at: start + 4)
        case 6 where size >= 17:
          let tab = number(Int32.self, at: start + 4)
          let index = number(Int32.self, at: start + 8)
          let length = number(Int32.self, at: start + 12)
          guard length > 0, length <= min(4096, size - 17) else { continue }
          let url = String(decoding: bytes[(start + 16)..<(start + 16 + length)], as: UTF8.self)
          tabs[tab, default: SessionTab()].navigations[index] = url
        case 7 where size >= 9: tabs[first, default: SessionTab()].current = number(Int32.self, at: start + 4)
        case 12 where size >= 6: tabs[first, default: SessionTab()].pinned = bytes[start + 4] != 0
        case 16: tabs[first] = nil
        case 17: closedWindows.insert(first)
        default: break
        }
      }
      guard complete else { return nil }
      return tabs.values.filter { !closedWindows.contains($0.window) }.sorted { ($0.window, $0.position) < ($1.window, $1.position) }.compactMap { tab in
        let fallback = tab.navigations.keys.sorted().last.flatMap { tab.navigations[$0] }
        return webURL(tab.navigations[tab.current] ?? fallback).map { ["url": $0, "pinned": tab.pinned] }
      }
    }
  }
}

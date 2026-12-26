import Foundation
import Compression
import SQLite3

/// Read only the browser data a person selected. Databases are read from a
/// temporary clone, so a browser that is still open (and holds its locks)
/// doesn't block the import. No credentials or cookies are requested.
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

  /// The Library folder the other browsers keep their data in; a test's own,
  /// so no test ever reads anybody's.
  static let library = ProcessInfo.processInfo.environment["MERLIN_IMPORT_TEST_LIBRARY"].map { URL(fileURLWithPath: $0) }
    ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library")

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

  // Saved sessions may be rewritten while we read. Take a byte snapshot
  // instead of retaining a memory mapping into another browser's live file.
  private static func checkFile(_ url: URL) throws {
    let attributes = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
    guard attributes.isRegularFile == true, attributes.isSymbolicLink == false else {
      throw ImportFailure("This browser file isn’t a regular file.")
    }
  }

  private static func contents(_ url: URL) throws -> Data {
    try checkFile(url)
    return try Data(contentsOf: url)
  }

  fileprivate static func dictionary(_ url: URL, plist: Bool = false) throws -> [String: Any] {
    let data = try contents(url)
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
        guard let info = try? directory.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey]),
              info.isDirectory == true, info.isSymbolicLink == false else { return nil }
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
      let ini = String(decoding: try contents(root.appendingPathComponent("profiles.ini")), as: UTF8.self)
      let found = ini.components(separatedBy: "[Profile").dropFirst().compactMap { section -> Profile? in
        var fields = [String: String]()
        for line in section.components(separatedBy: .newlines).dropFirst() {
          if line.hasPrefix("[") { break }
          let pair = line.split(separator: "=", maxSplits: 1)
          if pair.count == 2 { fields[String(pair[0])] = String(pair[1]) }
        }
        guard let path = fields["Path"] else { return nil }
        let directory: URL
        if fields["IsRelative"] == "0" {
          guard path.hasPrefix("/") else { return nil }
          directory = URL(fileURLWithPath: path)
        } else {
          directory = root.appendingPathComponent(path)
          guard directory.resolvingSymlinksInPath().path.hasPrefix(root.resolvingSymlinksInPath().path + "/") else { return nil }
        }
        // A profile that was never opened has no places database and nothing to bring.
        let places = directory.appendingPathComponent("places.sqlite")
        guard (try? checkFile(places)) != nil else { return nil }
        return Profile(id: path, name: fields["Name"] ?? directory.lastPathComponent, directory: directory, used: modified(places))
      }
      return found.sorted { $0.used > $1.used }
    }
  }

  /// Serialize only the categories requested by the person setting up Merlin.
  /// Rust discards all the batches if reading any selected source fails.
  static func read(browser: String, profile: String, categories: [String],
                   library: URL = library, emit: (String) -> Void) throws {
    guard let source = sources[browser] else { throw ImportFailure("Choose a source browser.") }
    let directory: URL
    do {
      let candidates = try profiles(source, library: library)
      guard let selected = candidates.first(where: { $0.id == profile }) else {
        throw ImportFailure("Choose an available profile in Import, or start fresh.")
      }
      directory = selected.directory
    } catch {
      throw failure(error, missing: "Merlin couldn’t find \(source.name) data on this Mac.")
    }

    for category in categories {
      let rows: [[String: Any]]
      do {
        switch category {
        case "bookmarks": rows = try bookmarks(directory, source, browser: browser, sidebar: !categories.contains("spaces"))
        // Shown first, to choose from (arcSpaces).
        case "spaces": continue
        case "history": rows = try history(directory, source.family)
        case "tabs":
          if browser == "arc", let sidebar = try arcSidebar(directory)?.tabs, !sidebar.isEmpty { rows = sidebar }
          else { rows = try tabs(directory, source.family) }
        default: throw ImportFailure("Choose a category in Import.")
        }
      } catch {
        let reason = failure(error, missing: missing(category, source))
        // A missing database on a fresh source profile means an empty category.
        if !reason.access, reason.errorDescription == missing(category, source) { continue }
        throw reason
      }

      // Each engine call accepts at most 20 entries and 64 KiB of JSON.
      // Long URLs, titles and folder paths can reach the byte limit first.
      var start = 0
      while start < rows.count {
        var count = min(batchSize, rows.count - start)
        while true {
          let entries = Array(rows[start..<(start + count)])
          let data = try JSONSerialization.data(withJSONObject: ["category": category, "entries": entries],
                                                options: [.withoutEscapingSlashes])
          if data.count <= 64 * 1024 {
            emit(String(decoding: data, as: UTF8.self))
            break
          }
          guard count > 1 else { throw ImportFailure("A browser item is too large to import.") }
          count /= 2
        }
        start += count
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

  fileprivate static func webURL(_ candidate: String?) -> String? {
    guard let candidate, candidate.utf8.count <= 4096,
      let parsed = URLComponents(string: candidate), let host = parsed.host, !host.isEmpty,
      parsed.user == nil, parsed.password == nil,
      ["https", "http"].contains(parsed.scheme?.lowercased() ?? "") else { return nil }
    return candidate
  }

  // MARK: Bookmarks

  private static func bookmarks(_ directory: URL, _ source: Source, browser: String,
                                sidebar: Bool) throws -> [[String: Any]] {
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
      var visited = Set<Int64>()
      func walk(_ parent: Int64, folders: [String], depth: Int = 0) {
        guard depth < 14, visited.insert(parent).inserted else { return }
        for child in children[parent] ?? [] {
          if child.folder {
            if child.guid == "tags________" { continue }
            if child.guid == "root________" { walk(child.id, folders: folders, depth: depth + 1); continue }
            if let mapped = roots[child.guid] { walk(child.id, folders: folders + mapped, depth: depth + 1); continue }
            walk(child.id, folders: child.title.isEmpty ? folders : folders + [child.title], depth: depth + 1)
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
      if browser == "arc", sidebar, let pinned = try arcSidebar(directory)?.pinned { result += pinned }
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
    try manager.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? manager.removeItem(at: folder) }
    let copy = folder.appendingPathComponent(file.lastPathComponent)
    try checkFile(file)
    try manager.copyItem(at: file, to: copy)
    // Refuse links on the copied files too, in case the source changed
    // during the clone. The system temporary directory can itself be an alias.
    try checkFile(copy)
    for suffix in ["-wal", "-journal"] where manager.fileExists(atPath: file.path + suffix) {
      let sidecar = URL(fileURLWithPath: file.path + suffix)
      do {
        try checkFile(sidecar)
        let journal = URL(fileURLWithPath: copy.path + suffix)
        try manager.copyItem(at: sidecar, to: journal)
        try checkFile(journal)
      } catch {
        // The source browser may have checkpointed and removed the journal.
        // Never open a potentially stale clone if the journal could not be copied.
        throw ImportFailure("Quit the source browser and try importing again.")
      }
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

  /// Arc's sidebar as it is saved: every tab and folder under its parent.
  /// The archive stores lists as alternating identifiers and objects, so
  /// every list is filtered by type.
  private struct ArcArchive {
    typealias Item = [String: Any]
    typealias Row = (url: String, title: String, folders: [String])
    let sidebar: Item
    private var children = [String: [Item]]()

    init?(_ file: URL) throws {
      let archive: Item
      do { archive = try SetupImport.dictionary(file) }
      catch CocoaError.fileReadNoSuchFile, CocoaError.fileNoSuchFile { return nil }
      let containers = ((archive["sidebar"] as? Item)?["containers"] as? [Any] ?? []).compactMap { $0 as? Item }
      guard let sidebar = containers.first(where: { $0["spaces"] != nil && $0["items"] != nil }) else {
        throw ImportFailure("Arc’s sidebar couldn’t be read.")
      }
      self.sidebar = sidebar
      for case let item as Item in sidebar["items"] as? [Any] ?? [] {
        if let parent = item["parentID"] as? String { children[parent, default: []].append(item) }
      }
    }

    static func file(_ library: URL) -> URL {
      library.appendingPathComponent("Application Support/Arc/StorableSidebar.json")
    }

    static func profileName(_ descriptor: Any?) -> String {
      let custom = (descriptor as? Item)?["custom"] as? Item
      return (custom?["_0"] as? Item)?["directoryBasename"] as? String ?? "Default"
    }

    static func pairs(_ value: Any?) -> [(Any, Any)] {
      let list = value as? [Any] ?? []
      return stride(from: 0, to: list.count - 1, by: 2).map { (list[$0], list[$0 + 1]) }
    }

    var spaces: [Item] { (sidebar["spaces"] as? [Any] ?? []).compactMap { $0 as? Item } }

    /// The tabs under `root`, each with the folders it is in. `visited`
    /// keeps a space's two lists of containers from giving a tab twice.
    func rows(_ root: String, _ visited: inout Set<String>, folders: [String] = [], depth: Int = 0) -> [Row] {
      guard depth < 14, visited.insert(root).inserted else { return [] }
      var rows = [Row]()
      for item in children[root] ?? [] {
        let data = item["data"] as? Item
        let tab = data?["tab"] as? Item
        if let url = SetupImport.webURL(tab?["savedURL"] as? String) {
          rows.append((url, item["title"] as? String ?? tab?["savedTitle"] as? String ?? "", folders))
        }
        guard let id = item["id"] as? String else { continue }
        let name = item["title"] as? String ?? ""
        let inside = data?["list"] != nil && !name.isEmpty ? folders + [name] : folders
        rows += self.rows(id, &visited, folders: inside, depth: depth + 1)
      }
      return rows
    }

    /// A profile's favourites, which all its spaces show.
    func favourites(of profile: String, _ visited: inout Set<String>) -> [Row] {
      var rows = [Row]()
      for (descriptor, id) in Self.pairs(sidebar["topAppsContainerIDs"]) where Self.profileName(descriptor) == profile {
        if let root = id as? String { rows += self.rows(root, &visited) }
      }
      return rows
    }

    /// A space's pinned tabs, and the ones open in it.
    func lists(of space: Item, _ visited: inout Set<String>) -> (pinned: [Row], open: [Row]) {
      var lists = (pinned: [Row](), open: [Row]())
      for (key, id) in Self.pairs(space["containerIDs"]) + Self.pairs(space["newContainerIDs"]) {
        let role = key as? String ?? (key as? Item)?.keys.first
        guard let root = id as? String, role == "pinned" || role == "unpinned" else { continue }
        let rows = self.rows(root, &visited)
        if role == "pinned" { lists.pinned += rows } else { lists.open += rows }
      }
      return lists
    }
  }

  /// Arc's sidebar in one list: Favorites and each space's Today tabs become
  /// tabs, its pinned tabs and folders become bookmarks.
  private static func arcSidebar(_ directory: URL) throws -> (tabs: [[String: Any]], pinned: [[String: Any]])? {
    let file = directory.deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("StorableSidebar.json")
    guard let archive = try ArcArchive(file) else { return nil }
    var visited = Set<String>()
    let profile = directory.lastPathComponent
    var tabs: [[String: Any]] = archive.favourites(of: profile, &visited).map { ["url": $0.url, "pinned": true] }
    var pinned = [[String: Any]]()
    let spaces = archive.spaces.filter { ArcArchive.profileName($0["profile"]) == profile }
    for (index, space) in spaces.enumerated() {
      let lists = archive.lists(of: space, &visited)
      let spaceFolder = spaces.count > 1 ? [spaceName(space, index)] : []
      pinned += lists.pinned.map { bookmark($0.url, $0.title, ["Imported from Arc", barFolder] + spaceFolder + $0.folders) }
      tabs += lists.open.map { ["url": $0.url, "pinned": false] }
    }
    return (tabs, pinned)
  }

  private static func spaceName(_ space: [String: Any], _ index: Int) -> String {
    (space["title"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Space \(index + 1)"
  }

  /// Whether Arc has left a sidebar here to bring spaces from.
  static func hasArcSpaces(library: URL = library) -> Bool {
    FileManager.default.fileExists(atPath: ArcArchive.file(library).path)
  }

  /// Arc's spaces, each as it is there: its name, icon and colours, its
  /// profile's favourites, its pinned tabs in their folders, and its open tabs.
  static func arcSpaces(library: URL = library) throws -> [[String: Any]] {
    let archive: ArcArchive
    do {
      guard let found = try ArcArchive(ArcArchive.file(library)) else {
        throw ImportFailure("Merlin couldn’t find Arc’s spaces on this Mac.")
      }
      archive = found
    } catch {
      throw failure(error, missing: "Merlin couldn’t find Arc’s spaces on this Mac.")
    }
    func page(_ row: ArcArchive.Row) -> [String: Any] { ["url": row.url, "title": row.title, "folders": row.folders] }
    return archive.spaces.enumerated().map { index, space in
      var visited = Set<String>()
      let lists = archive.lists(of: space, &visited)
      let look = space["customInfo"] as? [String: Any]
      let icon = look?["iconType"] as? [String: Any]
      return [
        "name": spaceName(space, index),
        "icon": icon?["emoji_v2"] as? String ?? icon?["icon"] as? String ?? "",
        "colors": arcColors(look?["windowTheme"] as? [String: Any]),
        "favourites": archive.favourites(of: ArcArchive.profileName(space["profile"]), &visited).map(page),
        "pinned": lists.pinned.map(page),
        "open": lists.open.map(page),
      ]
    }
  }

  /// A window theme's colours as "#rrggbb": its gradient's, up to three, or
  /// its one colour, or the middle of the palette Arc made from them.
  private static func arcColors(_ theme: [String: Any]?) -> [String] {
    func hex(_ value: Any?) -> String? {
      guard let color = value as? [String: Any], let red = color["red"] as? Double,
            let green = color["green"] as? Double, let blue = color["blue"] as? Double else { return nil }
      return "#" + [red, green, blue].map { String(format: "%02x", Int((min(max($0, 0), 1) * 255).rounded())) }.joined()
    }
    /// The first of what `read` makes of a value under `key`, however deep.
    func find<Found>(_ key: String, in value: Any?, depth: Int = 0, _ read: (Any) -> Found?) -> Found? {
      guard depth < 12, let item = value as? [String: Any] else { return nil }
      if let found = item[key].flatMap(read) { return found }
      for name in item.keys.sorted() {
        if let found = find(key, in: item[name], depth: depth + 1, read) { return found }
      }
      return nil
    }
    let background = theme?["background"]
    let gradient = find("baseColors", in: background) { ($0 as? [Any])?.compactMap(hex) } ?? []
    if !gradient.isEmpty { return Array(gradient.prefix(3)) }
    let one = find("baseColor", in: background, hex) ?? find("color", in: background, hex)
      ?? find("midTone", in: theme?["primaryColorPalette"], hex)
    return one.map { [$0] } ?? []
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
          // Ordering varies by schema. Never relax the open-tab filter.
          let openTabs = "SELECT url FROM bookmarks WHERE type = 0 AND deleted = 0 AND url LIKE 'http%'"
          try query(database, [openTabs + " ORDER BY parent, order_index", openTabs]) { row in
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
        guard let data = try? contents(directory.appendingPathComponent(file)),
          let decoded = try? firefoxSession(data) else { continue }
        return (decoded["windows"] as? [[String: Any]] ?? []).flatMap { window in
          (window["tabs"] as? [[String: Any]] ?? []).compactMap { tab in
            let entries = tab["entries"] as? [[String: Any]] ?? []
            let current = tab["index"] as? Int ?? entries.count
            guard current > 0, current <= entries.count, let url = webURL(entries[current - 1]["url"] as? String) else { return nil }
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
        if let data = try? contents(file),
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

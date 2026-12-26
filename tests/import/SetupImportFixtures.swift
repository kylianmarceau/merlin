// Run on macOS with tests/import/run.sh. All browser data is synthetic.
import Compression
import Foundation
import SQLite3

@main
struct SetupImportFixtures {
  static let manager = FileManager.default
  /// A visit a week ago, inside the 90 days Merlin imports.
  static let recent = Date().timeIntervalSince1970 - 7 * 86400
  static let names = ["chrome": "Chrome", "dia": "Dia", "brave": "Brave", "edge": "Edge", "helium": "Helium",
                      "firefox": "Firefox", "zen": "Zen", "safari": "Safari", "arc": "Arc"]

  static func main() throws {
    let library = manager.temporaryDirectory.appendingPathComponent("merlin-import-fixtures-" + UUID().uuidString)
    defer { try? manager.removeItem(at: library) }
    let chromiumRoots = ["chrome": "Google/Chrome", "dia": "Dia/User Data",
                         "brave": "BraveSoftware/Brave-Browser", "edge": "Microsoft Edge",
                         "helium": "net.imput.helium"]
    for root in chromiumRoots.values {
      try chromium(library.appendingPathComponent("Application Support/" + root + "/Default"))
      // Chromium's own profiles that hold no person's data.
      try chromium(library.appendingPathComponent("Application Support/" + root + "/System Profile"))
    }
    try firefox(library.appendingPathComponent("Application Support/zen"))
    try firefox(library.appendingPathComponent("Application Support/Firefox"))
    try safari(library.appendingPathComponent("Safari"))
    try arc(library.appendingPathComponent("Application Support/Arc"))
    let chrome = library.appendingPathComponent("Application Support/Google/Chrome")
    try manager.createSymbolicLink(at: chrome.appendingPathComponent("Linked Profile"),
                                   withDestinationURL: chrome.appendingPathComponent("Default"))
    let all = ["bookmarks", "history", "tabs"]
    let fixtureBrowsers = chromiumRoots.keys.sorted() + ["firefox", "zen", "safari", "arc"]
    for browser in fixtureBrowsers {
      let source = try SetupImport.list(browser, library: library)
      precondition(source.count == 1, "\(browser) profiles \(source)")
      var rows = [String: [[String: Any]]]()
      try SetupImport.read(browser: browser, profile: source[0]["id"]!, categories: all, library: library) { args in
        precondition(args.utf8.count <= 64 * 1024)
        let batch = try! JSONSerialization.jsonObject(with: Data(args.utf8)) as! [String: Any]
        let category = batch["category"] as! String
        let data = batch["entries"] as! [[String: Any]]
        precondition(data.count <= 20, "batches fit setup.importBatch")
        for row in data { precondition((row["url"] as? String)?.hasPrefix("https://example.test/") == true) }
        rows[category, default: []] += data
      }
      for category in all {
        let expected = browser == "arc" && category == "tabs" ? 2 : 1
        precondition(rows[category]?.count == expected, "\(browser) \(category) \(String(describing: rows[category]))")
      }
      // Bookmarks land in one folder per source, the source's bar inside it.
      let folders = rows["bookmarks"]?.first?["folders"] as? [String]
      precondition(folders == ["Imported from " + names[browser]!, SetupImport.barFolder], "\(browser) folders \(String(describing: folders))")
      if browser != "safari" { precondition(rows["tabs"]?.first?["pinned"] as? Bool == true, browser) }
    }
    do {
      try SetupImport.read(browser: "chrome", profile: "../unselected", categories: ["tabs"], library: library) { _ in
        fatalError("Nothing to send")
      }
      fatalError("Refuse to read profiles outside the picker")
    } catch is SetupImport.ImportFailure {}
    try safariTabsWithoutOrdering(library)
    try arcSpaces(library.appendingPathComponent("Other library"))
    try manager.removeItem(at: library.appendingPathComponent("Safari/History.db"))
    try SetupImport.read(browser: "safari", profile: "default", categories: ["history"], library: library) { _ in
      fatalError("A missing database is an empty category")
    }
    try SetupImport.read(browser: "chrome", profile: "Default", categories: [], library: library) { _ in
      fatalError("No categories were selected")
    }
    let many = (0..<42).map { ["name": "Long bookmark", "type": "url", "url":
      "https://example.test/\($0)/" + String(repeating: "b", count: 3900)] }
    try writeJSON(["roots": ["bookmark_bar": ["type": "folder", "children": many]]],
      library.appendingPathComponent("Application Support/Google/Chrome/Default/Bookmarks"))
    var count = 0
    try SetupImport.read(browser: "chrome", profile: "Default", categories: ["bookmarks"], library: library) { args in
      precondition(args.utf8.count <= 64 * 1024)
      let batch = try! JSONSerialization.jsonObject(with: Data(args.utf8)) as! [String: Any]
      precondition(batch["category"] as? String == "bookmarks", "Read only the selected category")
      count += (batch["entries"] as! [[String: Any]]).count
    }
    precondition(count == many.count)
    let history = chrome.appendingPathComponent("Default/History")
    let actual = history.deletingLastPathComponent().appendingPathComponent("other.sqlite")
    try manager.moveItem(at: history, to: actual)
    try manager.createSymbolicLink(at: history, withDestinationURL: actual)
    do {
      try SetupImport.read(browser: "chrome", profile: "Default", categories: ["history"], library: library) { _ in
        fatalError("Never import a linked database")
      }
      fatalError("A linked database must return an error")
    } catch is SetupImport.ImportFailure {}
    let missing = SetupImport.describe("edge", library: library.appendingPathComponent("nowhere"))
    precondition((missing["profiles"] as? [Any])?.isEmpty == true && missing["access"] as? Bool == false)
    print("Passed import fixtures for all nine browser sources")
  }

  static func writeJSON(_ value: Any, _ file: URL) throws {
    try JSONSerialization.data(withJSONObject: value).write(to: file)
  }

  static func writePlist(_ value: Any, _ file: URL) throws {
    try PropertyListSerialization.data(fromPropertyList: value, format: .binary, options: 0).write(to: file)
  }

  static func database(_ path: URL, _ statement: String) {
    var connection: OpaquePointer?
    precondition(sqlite3_open(path.path, &connection) == SQLITE_OK)
    defer { sqlite3_close(connection) }
    precondition(sqlite3_exec(connection, statement, nil, nil, nil) == SQLITE_OK)
  }

  static func chromium(_ profile: URL) throws {
    let sessions = profile.appendingPathComponent("Sessions")
    try manager.createDirectory(at: sessions, withIntermediateDirectories: true)
    try writeJSON(["roots": ["bookmark_bar": ["name": "Bookmarks bar", "type": "folder", "children": [
      ["name": "Example", "type": "url", "url": "https://example.test/bookmark"],
      ["name": "Credentials", "type": "url", "url": "https://user:password@example.test/private"],
      ["name": "File", "type": "url", "url": "file:///test"],
      ["name": "Script", "type": "url", "url": "javascript:alert(1)"],
    ]], "other": ["name": "Other bookmarks", "type": "folder", "children": [[String: Any]]()]]],
      profile.appendingPathComponent("Bookmarks"))
    let visited = Int64((recent + 11644473600) * 1000000)
    database(profile.appendingPathComponent("History"), """
      CREATE TABLE urls(url TEXT, title TEXT, last_visit_time INTEGER, visit_count INTEGER, hidden INTEGER DEFAULT 0);
      INSERT INTO urls VALUES('https://example.test/history','Example',\(visited),2,0);
      INSERT INTO urls VALUES('https://example.test/frame','Frame',\(visited),1,1);
      INSERT INTO urls VALUES('https://example.test/old','Old',13000000000000000,1,0);
      """)
    func littleEndian<T: FixedWidthInteger>(_ value: T) -> Data {
      withUnsafeBytes(of: value.littleEndian) { Data($0) }
    }
    func record(_ command: UInt8, _ body: Data) -> Data {
      littleEndian(UInt16(body.count + 1)) + Data([command]) + body
    }
    let url = Data("https://example.test/tab".utf8)
    let navigated = littleEndian(Int32(0)) + littleEndian(Int32(1)) + littleEndian(Int32(0))
      + littleEndian(Int32(url.count)) + url
    let session = littleEndian(UInt32(0x53534e53)) + littleEndian(UInt32(3))
      + record(0, littleEndian(Int32(2)) + littleEndian(Int32(1)))
      + record(6, navigated) + record(12, littleEndian(Int32(1)) + Data([1])) + record(255, Data())
    try session.write(to: sessions.appendingPathComponent("Session_100"))
  }

  static func firefox(_ root: URL) throws {
    let profile = root.appendingPathComponent("Profiles/default")
    try manager.createDirectory(at: profile, withIntermediateDirectories: true)
    // A profile created but never opened has no places database and isn't offered.
    try manager.createDirectory(at: root.appendingPathComponent("Profiles/unused"), withIntermediateDirectories: true)
    let ini = "[Profile1]\nName=Unused\nIsRelative=1\nPath=Profiles/unused\n\n[Profile0]\nName=Test profile\nIsRelative=1\nPath=Profiles/default\n"
    try Data(ini.utf8).write(to: root.appendingPathComponent("profiles.ini"))
    database(profile.appendingPathComponent("places.sqlite"), """
      CREATE TABLE moz_places(id INTEGER, url TEXT, title TEXT, last_visit_date INTEGER, visit_count INTEGER, hidden INTEGER DEFAULT 0);
      CREATE TABLE moz_bookmarks(id INTEGER, parent INTEGER, position INTEGER, title TEXT, fk INTEGER, type INTEGER, guid TEXT);
      INSERT INTO moz_places VALUES(1,'https://example.test/history','Example',\(Int64(recent * 1000000)),1,0);
      INSERT INTO moz_bookmarks VALUES(1,0,0,'',NULL,2,'root________'),(2,1,0,'toolbar',NULL,2,'toolbar_____'),
        (3,2,0,'Example',1,1,'aaaaaaaaaaaa'),(4,1,1,'tags',NULL,2,'tags________'),(5,4,0,'reading',NULL,2,'bbbbbbbbbbbb'),
        (6,5,0,'Example',1,1,'cccccccccccc');
      """)
    let data = try JSONSerialization.data(withJSONObject: ["windows": [["tabs": [
      ["index": 1, "pinned": true, "entries": [["url": "https://example.test/tab"]]],
    ]]]])
    var compressed = Data(count: 4096)
    let written = compressed.withUnsafeMutableBytes { target in
      data.withUnsafeBytes { source in
        compression_encode_buffer(target.bindMemory(to: UInt8.self).baseAddress!, target.count,
          source.bindMemory(to: UInt8.self).baseAddress!, source.count, nil, COMPRESSION_LZ4_RAW)
      }
    }
    precondition(written > 0)
    var length = UInt32(data.count).littleEndian
    let session = Data("mozLz40\0".utf8) + withUnsafeBytes(of: &length) { Data($0) } + compressed.prefix(written)
    try session.write(to: profile.appendingPathComponent("sessionstore.jsonlz4"))
  }

  static func safari(_ root: URL) throws {
    try manager.createDirectory(at: root, withIntermediateDirectories: true)
    try writePlist(["Children": [["Title": "BookmarksBar", "WebBookmarkType": "WebBookmarkTypeList", "Children": [
      ["URIDictionary": ["title": "Example"], "URLString": "https://example.test/bookmark", "WebBookmarkType": "WebBookmarkTypeLeaf"],
    ]]]], root.appendingPathComponent("Bookmarks.plist"))
    database(root.appendingPathComponent("History.db"), """
      CREATE TABLE history_items(id INTEGER, url TEXT, visit_count INTEGER);
      CREATE TABLE history_visits(id INTEGER, history_item INTEGER, title TEXT, visit_time REAL);
      INSERT INTO history_items VALUES(1,'https://example.test/history',1);
      INSERT INTO history_visits VALUES(1,1,'Example',\(recent - 978307200));
      """)
    try writePlist(["SessionWindows": [["TabStates": [["TabURL": "https://example.test/tab"]]]]],
                   root.appendingPathComponent("LastSession.plist"))
  }

  static func safariTabsWithoutOrdering(_ library: URL) throws {
    try manager.removeItem(at: library.appendingPathComponent("Safari/LastSession.plist"))
    let container = library.appendingPathComponent("Containers/com.apple.Safari/Data/Library/Safari")
    try manager.createDirectory(at: container, withIntermediateDirectories: true)
    database(container.appendingPathComponent("SafariTabs.db"), """
      CREATE TABLE bookmarks(type INTEGER, deleted INTEGER, url TEXT);
      INSERT INTO bookmarks VALUES(0,0,'https://example.test/open'),
                                  (0,1,'https://example.test/deleted'),
                                  (1,0,'https://example.test/group');
      """)
    var urls = [String]()
    try SetupImport.read(browser: "safari", profile: "default", categories: ["tabs"], library: library) { args in
      let batch = try! JSONSerialization.jsonObject(with: Data(args.utf8)) as! [String: Any]
      urls += (batch["entries"] as! [[String: Any]]).map { $0["url"] as! String }
    }
    precondition(urls == ["https://example.test/open"], "Only open Safari tabs may be imported")
  }

  // Arc's archive stores lists as alternating identifiers and objects.
  static func arc(_ root: URL) throws {
    let profile = root.appendingPathComponent("User Data/Default")
    try manager.createDirectory(at: profile, withIntermediateDirectories: true)
    try writeJSON([String: String](), profile.appendingPathComponent("Preferences"))
    let visited = Int64((recent + 11644473600) * 1000000)
    database(profile.appendingPathComponent("History"), """
      CREATE TABLE urls(url TEXT, title TEXT, last_visit_time INTEGER, visit_count INTEGER, hidden INTEGER DEFAULT 0);
      INSERT INTO urls VALUES('https://example.test/history','Example',\(visited),2,0);
      """)
    func tab(_ id: String, _ parent: String, _ url: String) -> [String: Any] {
      ["id": id, "parentID": parent, "title": "Example", "data": ["tab": ["savedURL": url]]]
    }
    try writeJSON(["sidebar": ["containers": [["global": [String: String]()], [
      "topAppsContainerIDs": [["default": true], "favorites"],
      "spaces": ["space-1", ["id": "space-1", "profile": ["default": true],
                             "containerIDs": ["unpinned", "today", "pinned", "kept"]]],
      "items": [
        "a", tab("a", "favorites", "https://example.test/favorite"),
        "b", tab("b", "today", "https://example.test/today"),
        "c", tab("c", "kept", "https://example.test/pinned"),
      ],
    ]]]], root.appendingPathComponent("StorableSidebar.json"))
  }

  /// Every space comes back as Arc has it: its own look, its profile's
  /// favourites, its pinned tabs in their folders, and its open tabs.
  static func arcSpaces(_ library: URL) throws {
    precondition(!SetupImport.hasArcSpaces(library: library), "Arc was never here")
    do {
      _ = try SetupImport.arcSpaces(library: library)
      fatalError("There is nothing to read")
    } catch is SetupImport.ImportFailure {}
    let root = library.appendingPathComponent("Application Support/Arc")
    try manager.createDirectory(at: root, withIntermediateDirectories: true)
    func tab(_ id: String, _ parent: String, _ name: String) -> [Any] {
      [id, ["id": id, "parentID": parent, "data": ["tab": ["savedURL": "https://example.test/" + name, "savedTitle": name]]]]
    }
    func folder(_ id: String, _ parent: String, _ name: String) -> [Any] {
      [id, ["id": id, "parentID": parent, "title": name, "data": ["list": [String: String]()]]]
    }
    func color(_ red: Double, _ green: Double, _ blue: Double) -> [String: Any] {
      ["red": red, "green": green, "blue": blue, "alpha": 1, "colorSpace": "extendedSRGB"]
    }
    func theme(_ content: [String: Any]) -> [String: Any] {
      ["background": ["single": ["_0": ["style": ["color": ["_0": content]]]]],
       "primaryColorPalette": ["midTone": color(0, 1, 0)]]
    }
    let work: [String: Any] = ["custom": ["_0": ["directoryBasename": "Profile 1", "machineID": "x"]]]
    let spaces: [Any] = [
      "s1", ["id": "s1", "title": "Home", "profile": ["default": true],
             "containerIDs": ["unpinned", "s1-open", "pinned", "s1-kept"],
             "newContainerIDs": [["unpinned": ["_0": ["shared": [String: String]()]]], "s1-open", ["pinned": [String: String]()], "s1-kept"],
             "customInfo": ["iconType": ["emoji": 128640, "emoji_v2": "🚀"],
                            "windowTheme": theme(["blendedGradient": ["_0": ["baseColors": [color(1, 0, 0), color(0, 0, 1)]]]])]],
      "s2", ["id": "s2", "title": "Work", "profile": work,
             "containerIDs": ["unpinned", "s2-open", "pinned", "s2-kept"],
             "customInfo": ["iconType": ["icon": "star"],
                            "windowTheme": theme(["blendedSingleColor": ["_0": ["color": color(1.2, 0.5, -0.1)]]])]],
      "s3", ["id": "s3", "profile": ["default": true], "containerIDs": ["unpinned", "s3-open", "pinned", "s3-kept"],
             "customInfo": ["windowTheme": ["primaryColorPalette": ["midTone": color(0, 1, 0)]]]],
      "s4", ["id": "s4", "title": "", "profile": ["default": true]],
    ]
    let items: [[Any]] = [
      tab("a", "top", "favourite"), tab("b", "top-work", "work-favourite"),
      tab("c", "s1-open", "open"), tab("d", "s1-kept", "loose"),
      folder("f", "s1-kept", "Trips"), tab("e", "f", "trip"), folder("g", "f", "Japan"), tab("h", "g", "kyoto"),
      tab("i", "s2-kept", "work"), ["bad", ["id": "bad", "parentID": "s2-open", "data": ["tab": ["savedURL": "file:///etc/hosts"]]]],
    ]
    try writeJSON(["sidebar": ["containers": [["global": [String: String]()], [
      "topAppsContainerIDs": [["default": true], "top", work, "top-work"], "spaces": spaces, "items": items.flatMap { $0 },
    ]]]], root.appendingPathComponent("StorableSidebar.json"))

    precondition(SetupImport.hasArcSpaces(library: library))
    let read = try SetupImport.arcSpaces(library: library)
    func names(_ space: [String: Any], _ list: String) -> [String] {
      (space[list] as! [[String: Any]]).map { (($0["folders"] as! [String]) + [$0["title"] as! String]).joined(separator: "/") }
    }
    precondition(read.map { $0["name"] as! String } == ["Home", "Work", "Space 3", "Space 4"], "\(read)")
    precondition(read.map { $0["icon"] as! String } == ["🚀", "star", "", ""], "\(read)")
    precondition(read.map { $0["colors"] as! [String] } == [["#ff0000", "#0000ff"], ["#ff8000"], ["#00ff00"], []], "\(read)")
    precondition(read.map { names($0, "favourites") } == [["favourite"], ["work-favourite"], ["favourite"], ["favourite"]], "\(read)")
    precondition(names(read[0], "pinned") == ["loose", "Trips/trip", "Trips/Japan/kyoto"], "\(read[0])")
    precondition(names(read[0], "open") == ["open"], "\(read[0])")
    precondition(names(read[1], "pinned") == ["work"] && names(read[1], "open").isEmpty, "\(read[1])")
  }
}

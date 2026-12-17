import AppKit

// First-run setup's macOS side for the GPUI shell (SetupSystem.swift in
// packages/shell/macos, SetupImport.swift in packages/engine/macos), as C
// functions ("The Swift that stays" in docs/gpui/README.md). Rust calls them on the
// main thread. A function that answers calls `answer` once, on the main
// thread, with the caller's context.

/// An answer: the caller's context, then text.
public typealias MerlinSetupAnswer = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<CChar>) -> Void

/// How Rust makes an engine call for SetupImport's batches: a window, a
/// method and its JSON, then where the reply goes.
public typealias MerlinEngineCaller = @convention(c) (
  UnsafePointer<CChar>, UnsafePointer<CChar>, UnsafePointer<CChar>, UnsafeMutableRawPointer?, MerlinSetupAnswer
) -> Void

private var engineCaller: MerlinEngineCaller?

@_cdecl("merlin_setup_set_engine_caller")
public func merlinSetupSetEngineCaller(_ caller: MerlinEngineCaller?) {
  engineCaller = caller
}

/// The engine as SetupImport reaches it; the React host has its own in
/// MerlinEngineBridge.mm. Called on the main thread.
enum MerlinEngineBridge {
  private final class Reply { var text = "" }

  static func callWindow(_ window: String, method: String, arguments: String) -> String {
    guard let engineCaller else { return #"{"ok":false,"error":"The browser engine isn’t running."}"# }
    let reply = Reply()
    let context = Unmanaged.passUnretained(reply).toOpaque()
    window.withCString { w in
      method.withCString { m in
        arguments.withCString { a in
          engineCaller(w, m, a, context) { context, text in
            guard let context else { return }
            Unmanaged<Reply>.fromOpaque(context).takeUnretainedValue().text = String(cString: text)
          }
        }
      }
    }
    return reply.text
  }
}

private func json(_ value: Any) -> String {
  guard let data = try? JSONSerialization.data(withJSONObject: value) else { return "null" }
  return String(decoding: data, as: UTF8.self)
}

private func reply(_ answer: MerlinSetupAnswer?, _ context: UnsafeMutableRawPointer?, _ text: String) {
  text.withCString { answer?(context, $0) }
}

/// Whether macOS opens web links in this app.
@_cdecl("merlin_setup_is_default_browser")
public func merlinSetupIsDefaultBrowser() -> Bool { DefaultBrowser.isDefault }

/// Asks macOS to make Merlin the browser; answers "1" when it is.
@_cdecl("merlin_setup_make_default_browser")
public func merlinSetupMakeDefaultBrowser(_ context: UnsafeMutableRawPointer?, _ answer: MerlinSetupAnswer?) {
  DefaultBrowser.make { reply(answer, context, $0 ? "1" : "0") }
}

/// The seven-day trial's check-in, when it is due.
@_cdecl("merlin_setup_check_default_trial")
public func merlinSetupCheckDefaultTrial() { SetupSystem.checkDefaultTrial() }

@_cdecl("merlin_setup_in_dock")
public func merlinSetupInDock() -> Bool { SetupSystem.inDock }

/// Keeps Merlin in the Dock; answers "" or why not.
@_cdecl("merlin_setup_add_to_dock")
public func merlinSetupAddToDock(_ context: UnsafeMutableRawPointer?, _ answer: MerlinSetupAnswer?) {
  do {
    _ = try SetupSystem.addToDock()
    reply(answer, context, "")
  } catch {
    reply(answer, context, error.localizedDescription)
  }
}

/// Links the bundled CLI into ~/.local/bin; answers {"path"} or {"error"}.
@_cdecl("merlin_setup_install_cli")
public func merlinSetupInstallCli(_ context: UnsafeMutableRawPointer?, _ answer: MerlinSetupAnswer?) {
  do {
    reply(answer, context, json(["path": try SetupSystem.installCli()]))
  } catch {
    reply(answer, context, json(["error": error.localizedDescription]))
  }
}

/// Of the bundle IDs in the JSON array, the ones installed, as a JSON array.
@_cdecl("merlin_setup_installed_apps")
public func merlinSetupInstalledApps(_ ids: UnsafePointer<CChar>, _ context: UnsafeMutableRawPointer?,
                                     _ answer: MerlinSetupAnswer?) {
  let list = (try? JSONSerialization.jsonObject(with: Data(String(cString: ids).utf8))) as? [String] ?? []
  reply(answer, context, json(list.filter { NSWorkspace.shared.urlForApplication(withBundleIdentifier: $0) != nil }))
}

/// Browsers whose data is on this Mac, as a JSON array of setup's ids.
@_cdecl("merlin_setup_import_sources")
public func merlinSetupImportSources(_ context: UnsafeMutableRawPointer?, _ answer: MerlinSetupAnswer?) {
  DispatchQueue.global(qos: .userInitiated).async {
    let found = json(SetupImport.available())
    DispatchQueue.main.async { reply(answer, context, found) }
  }
}

/// A browser's profiles: {"profiles": [{"id", "name"}], "error"?, "access"?}.
@_cdecl("merlin_setup_import_profiles")
public func merlinSetupImportProfiles(_ browser: UnsafePointer<CChar>, _ context: UnsafeMutableRawPointer?,
                                      _ answer: MerlinSetupAnswer?) {
  let id = String(cString: browser)
  DispatchQueue.global(qos: .userInitiated).async {
    let found = json(SetupImport.describe(id))
    DispatchQueue.main.async { reply(answer, context, found) }
  }
}

/// Opens Privacy & Security › Full Disk Access.
@_cdecl("merlin_setup_open_import_access")
public func merlinSetupOpenImportAccess() -> Bool { SetupImport.openAccessSettings() }

/// Imports the JSON array of categories from a profile into a window's
/// profile; answers each category's result as a JSON array.
@_cdecl("merlin_setup_import")
public func merlinSetupImport(_ window: UnsafePointer<CChar>, _ browser: UnsafePointer<CChar>,
                              _ profile: UnsafePointer<CChar>, _ categories: UnsafePointer<CChar>,
                              _ context: UnsafeMutableRawPointer?, _ answer: MerlinSetupAnswer?) {
  let (window, browser, profile) = (String(cString: window), String(cString: browser), String(cString: profile))
  let chosen = (try? JSONSerialization.jsonObject(with: Data(String(cString: categories).utf8))) as? [String] ?? []
  DispatchQueue.global(qos: .userInitiated).async {
    let results = json(SetupImport.run(window: window, browser: browser, profile: profile, categories: chosen))
    DispatchQueue.main.async { reply(answer, context, results) }
  }
}

/// Puts text on the pasteboard.
@_cdecl("merlin_setup_copy_text")
public func merlinSetupCopyText(_ text: UnsafePointer<CChar>) {
  NSPasteboard.general.clearContents()
  NSPasteboard.general.setString(String(cString: text), forType: .string)
}

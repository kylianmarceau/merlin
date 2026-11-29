import AppKit

// A signed app that hosts the real native updater without Chromium or a profile.
@main
enum Fixture {
  @MainActor
  static func main() throws {
    let app = Bundle.main.bundleURL.resolvingSymlinksInPath()
    let root = app.deletingLastPathComponent()
    let version = Bundle.main.object(forInfoDictionaryKey: "MerlinVersion") as! String
    let arguments = CommandLine.arguments

    if arguments.count == 6 && arguments[1] == "--merlin-install-update" {
      let replacement = URL(fileURLWithPath: arguments[3]).appendingPathComponent("Merlin.app")
      if FileManager.default.fileExists(atPath: root.appendingPathComponent("reject-staged-update").path) {
        // Corrupt a sealed resource after preparation, before the installer rechecks it.
        try Data("invalid signature".utf8).write(to: replacement.appendingPathComponent("Contents/Resources/sealed"))
      }
      exit(ShellUpdate.finish(pid: pid_t(arguments[2])!, stagePath: arguments[3],
                              current: arguments[4], version: arguments[5]) { message in
        let quarantined = getxattr(replacement.path, "com.apple.quarantine", nil, 0, 0, XATTR_NOFOLLOW) >= 0
        try! "\(message)\nquarantined=\(quarantined)\n"
          .write(to: root.appendingPathComponent("installer-error"), atomically: true, encoding: .utf8)
      })
    }

    let eligible = ShellUpdate.canInstall()
    if arguments.dropFirst().first == "--probe" {
      precondition(!eligible)
      Task {
        do {
          try await ShellUpdate.install(tag: "v1.0.4", current: version) { _, _ in
            fatalError("A translocated app tried to fetch an update")
          }
          exit(1)
        } catch {
          guard error.localizedDescription.contains("temporary macOS location") else { exit(1) }
          exit(0)
        }
      }
      dispatchMain()
    }

    let marker = root.appendingPathComponent("started-\(version)")
    try "\(getpid())\n\(app.path)\n\(eligible)\n".write(to: marker, atomically: true, encoding: .utf8)
    let request = root.appendingPathComponent("update-request")
    Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in
      // Clean up a fixture relaunched by Launch Services if the test exits.
      guard FileManager.default.fileExists(atPath: root.path) else { exit(0) }
      guard let tag = try? String(contentsOf: request, encoding: .utf8) else { return }
      try! FileManager.default.removeItem(at: request)
      if tag == "quit" { exit(0) }
      Task {
        do {
          try await ShellUpdate.install(tag: tag, current: version) { url, destination in
            let source = root.appendingPathComponent("releases").appendingPathComponent(url.lastPathComponent)
            try FileManager.default.copyItem(at: source, to: destination)
          }
        } catch {
          try! error.localizedDescription.write(to: root.appendingPathComponent("install-error"),
                                               atomically: true, encoding: .utf8)
        }
      }
    }
    NSApplication.shared.run()
  }
}

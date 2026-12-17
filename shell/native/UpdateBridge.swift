// Updates for the GPUI shell (`state/updates.ts` and `platform/shell`'s
// update functions): GitHub's release list, and ShellUpdate's installer.
// Answers come on the main thread.
import Foundation

private let releasesURL = URL(string: "https://api.github.com/repos/kylianmarceau/merlin/releases?per_page=30")!

/// An answer: the caller's context, then text.
public typealias MerlinUpdateAnswer = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<CChar>) -> Void

private func answerOnMain(_ answer: MerlinUpdateAnswer?, _ context: UnsafeMutableRawPointer?, _ text: String) {
  DispatchQueue.main.async { text.withCString { answer?(context, $0) } }
}

/// Whether this copy can replace itself: a release, signed, not translocated.
@_cdecl("merlin_update_can_install")
public func merlinUpdateCanInstall() -> Bool { ShellUpdate.canInstall() }

/// GitHub's latest releases; answers {"status", "body"} or {"error"}.
@_cdecl("merlin_update_releases")
public func merlinUpdateReleases(_ context: UnsafeMutableRawPointer?, _ answer: MerlinUpdateAnswer?) {
  var request = URLRequest(url: releasesURL)
  request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
  // A generic client name: nothing about the person goes with the request.
  request.setValue("Merlin", forHTTPHeaderField: "User-Agent")
  let session = URLSession(configuration: .ephemeral)
  session.dataTask(with: request) { data, response, error in
    var reply: [String: Any] = [:]
    if let error {
      reply["error"] = error.localizedDescription
    } else {
      reply["status"] = (response as? HTTPURLResponse)?.statusCode ?? 0
      reply["body"] = String(decoding: data ?? Data(), as: UTF8.self)
    }
    let json = (try? JSONSerialization.data(withJSONObject: reply)).map { String(decoding: $0, as: UTF8.self) }
    answerOnMain(answer, context, json ?? #"{"error":"GitHub's answer couldn't be read."}"#)
  }.resume()
  session.finishTasksAndInvalidate()
}

/// Downloads, checks and installs `tag`, then quits for the installer.
/// Answers why not when it can't; a successful install ends the process.
@_cdecl("merlin_update_install")
public func merlinUpdateInstall(_ tag: UnsafePointer<CChar>, _ current: UnsafePointer<CChar>,
                                _ context: UnsafeMutableRawPointer?, _ answer: MerlinUpdateAnswer?) {
  let (tag, current) = (String(cString: tag), String(cString: current))
  Task {
    do {
      try await ShellUpdate.install(tag: tag, current: current)
      answerOnMain(answer, context, "")
    } catch {
      answerOnMain(answer, context, error.localizedDescription)
    }
  }
}

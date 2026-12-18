import Foundation

/// A synchronous callback invoked on the background thread that called us.
/// Its string is a batch for the engine or a human-readable failure message.
public typealias MerlinImportBatch = @convention(c) (UnsafeMutableRawPointer, UnsafePointer<CChar>, Bool) -> Void

@_cdecl("merlin_onboarding_read_import")
public func merlinOnboardingReadImport(_ browser: UnsafePointer<CChar>, _ profile: UnsafePointer<CChar>,
                                      _ categories: UnsafePointer<CChar>, _ context: UnsafeMutableRawPointer,
                                      _ emit: MerlinImportBatch) {
  autoreleasepool {
    do {
      let selected = String(cString: categories).split(separator: ",").map(String.init)
      try SetupImport.read(browser: String(cString: browser), profile: String(cString: profile), categories: selected) { json in
        json.withCString { emit(context, $0, false) }
      }
    } catch {
      let message = (error as? SetupImport.ImportFailure)?.errorDescription ?? "Merlin couldn’t read the selected data."
      message.withCString { emit(context, $0, true) }
    }
  }
}

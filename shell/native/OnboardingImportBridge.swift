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

@_cdecl("merlin_arc_available")
public func merlinArcAvailable() -> Bool { SetupImport.hasArcSpaces() }

/// Gives Arc's spaces as one JSON list, or a readable failure.
@_cdecl("merlin_arc_spaces")
public func merlinArcSpaces(_ context: UnsafeMutableRawPointer, _ emit: MerlinImportBatch) {
  autoreleasepool {
    do {
      let data = try JSONSerialization.data(withJSONObject: SetupImport.arcSpaces(), options: [.withoutEscapingSlashes])
      String(decoding: data, as: UTF8.self).withCString { emit(context, $0, false) }
    } catch {
      let message = (error as? SetupImport.ImportFailure)?.errorDescription ?? "Arc’s spaces couldn’t be read."
      message.withCString { emit(context, $0, true) }
    }
  }
}

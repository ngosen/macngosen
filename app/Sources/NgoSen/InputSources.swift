import Carbon
import Foundation

/// The input sources macOS knows for this bundle, enabled or not.
func inputSources(bundleID: String) -> [TISInputSource] {
    let filter = [kTISPropertyBundleID as String: bundleID] as CFDictionary
    guard let list = TISCreateInputSourceList(filter, true)?.takeRetainedValue() else { return [] }
    return list as? [TISInputSource] ?? []
}

private func flag(_ source: TISInputSource, _ key: CFString) -> Bool {
    guard let raw = TISGetInputSourceProperty(source, key) else { return false }
    return CFBooleanGetValue(Unmanaged<CFBoolean>.fromOpaque(raw).takeUnretainedValue())
}

private func identifier(_ source: TISInputSource) -> String {
    guard let raw = TISGetInputSourceProperty(source, kTISPropertyInputSourceID) else { return "?" }
    return Unmanaged<CFString>.fromOpaque(raw).takeUnretainedValue() as String
}

/// One line per source, for the registration probe to record.
func printStatus(bundleID: String) {
    let sources = inputSources(bundleID: bundleID)
    print("bundle: \(bundleID)")
    print("sources: \(sources.count)")
    for source in sources {
        print(
            "source: \(identifier(source))"
                + " enabled=\(flag(source, kTISPropertyInputSourceIsEnabled))"
                + " selectable=\(flag(source, kTISPropertyInputSourceIsSelectCapable))"
                + " selected=\(flag(source, kTISPropertyInputSourceIsSelected))")
    }
}

/// Asks macOS to register the bundle this executable runs from.
func register(bundle: Bundle) -> OSStatus {
    TISRegisterInputSource(bundle.bundleURL as CFURL)
}

func setEnabled(_ enabled: Bool, bundleID: String) -> [OSStatus] {
    inputSources(bundleID: bundleID).map {
        enabled ? TISEnableInputSource($0) : TISDisableInputSource($0)
    }
}

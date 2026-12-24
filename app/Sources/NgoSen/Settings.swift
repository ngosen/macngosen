import AppKit
import CField

/// What the user chose in the menu. Which names are valid is decided in
/// Rust; this only stores and shows them.
enum Settings {
    static let methods = ["Telex", "VNI", "Telex + VNI"]
    private static let methodKey = "InputMethod"
    // The names of the table shared with Linux and Windows.
    private static let toneKey = "ModernStyle"
    private static let plainKey = "PlainApps"

    /// The input method in use, as Rust answered.
    private(set) static var method = 0

    /// Stored as a number, as the table says; read through Rust, which knows the default.
    private static func meaning(_ key: String) -> String {
        let stored: String?
        switch UserDefaults.standard.object(forKey: key) {
        case let text as String: stored = text
        case let number as NSNumber: stored = number.stringValue
        default: stored = nil
        }
        let answer = stored.map { text in text.withCString { mnf_setting_meaning(key, $0) } } ?? mnf_setting_meaning(key, nil)
        return answer.map { String(cString: $0) } ?? ""
    }

    static var modernTone: Bool { meaning(toneKey) == "1" }

    private static var applied: (method: String, tone: Bool)?

    /// Hands the stored choices to the engine when they are not the ones
    /// it has. Asked at every key: the choice can also be made from outside,
    /// with `defaults write`.
    static func refresh() {
        let stored = meaning(methodKey)
        let tone = modernTone
        if let applied, applied.method == stored, applied.tone == tone { return }
        applied = (stored, tone)
        method = Int(mnf_settings(stored, tone ? 1 : 0))
    }

    static func choose(method index: Int) {
        guard methods.indices.contains(index) else { return }
        UserDefaults.standard.set(methods[index], forKey: methodKey)
        refresh()
    }

    static func toggleModernTone() {
        UserDefaults.standard.set(modernTone ? 0 : 1, forKey: toneKey)
        refresh()
    }

    private static var plainList: [String] {
        UserDefaults.standard.stringArray(forKey: plainKey) ?? []
    }

    static func isOff(in bundle: String) -> Bool {
        let list = plainList
        return !list.isEmpty && mnf_plain_app(list.joined(separator: "\n"), bundle) == 1
    }

    static func toggleOff(in bundle: String) {
        guard !bundle.isEmpty else { return }
        var list = plainList
        if isOff(in: bundle) {
            // Every entry that names the application goes, also one that
            // names it by its beginning.
            list.removeAll { mnf_plain_app($0, bundle) == 1 }
        } else {
            list.append(bundle)
        }
        UserDefaults.standard.set(list, forKey: plainKey)
    }

    /// The name the user knows the application by.
    static func name(of bundle: String) -> String {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundle) else { return bundle }
        let name = FileManager.default.displayName(atPath: url.path)
        return name.hasSuffix(".app") ? String(name.dropLast(4)) : name
    }
}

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

    static var modernTone: Bool { Stored.meaning(toneKey) == "1" }

    private static var applied: String?

    /// Hands the stored choices to the engine when they are not the ones
    /// it has. Asked at every key: the choice can also be made from outside,
    /// in the settings window or with `defaults write`.
    static func refresh() {
        let lines = Stored.lines()
        if applied == lines { return }
        applied = lines
        method = Int(mnf_settings_stored(lines))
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

/// The stored settings macOS acts on. Which they are, and what a value means, is decided in Rust.
enum Stored {
    /// Whether each setting is stored as a number rather than as text, by name.
    static let numbers: [String: Bool] = {
        var all: [String: Bool] = [:]
        for line in String(cString: mnf_settings_kinds()).split(separator: "\n") {
            let parts = line.split(separator: "\t")
            if parts.count == 2 { all[String(parts[0])] = parts[1] == "number" }
        }
        return all
    }()
    private static let names = numbers.keys.sorted()

    /// The input method's preferences, also from the settings window, which is a bundle of its own.
    static let defaults: UserDefaults = {
        guard let id = Bundle.main.bundleIdentifier, id.hasSuffix(SettingsWindow.suffix) else { return .standard }
        return UserDefaults(suiteName: String(id.dropLast(SettingsWindow.suffix.count))) ?? .standard
    }()

    /// The stored value as text, whatever type it was written with.
    static func text(_ name: String) -> String? {
        switch defaults.object(forKey: name) {
        case let text as String: return text
        case let number as NSNumber: return number.stringValue
        default: return nil
        }
    }

    /// Every stored setting: a name, a tab and the value on each line.
    static func lines() -> String {
        var all = ""
        for name in names {
            // A value with a line break or a tab in it is not one of the table's.
            guard let value = text(name), !value.contains(where: { $0 == "\n" || $0 == "\t" }) else { continue }
            all += "\(name)\t\(value)\n"
        }
        return all
    }

    /// What the stored value means: one of the setting's values.
    static func meaning(_ name: String) -> String {
        let answer: UnsafePointer<CChar>?
        if let value = text(name) {
            answer = value.withCString { mnf_setting_meaning(name, $0) }
        } else {
            answer = mnf_setting_meaning(name, nil)
        }
        return answer.map { String(cString: $0) } ?? ""
    }

    static func write(_ name: String, _ value: String?) {
        guard let number = numbers[name] else { return }
        if let value {
            if number, let n = Int(value) { defaults.set(n, forKey: name) } else { defaults.set(value, forKey: name) }
        } else {
            defaults.removeObject(forKey: name)
        }
    }
}

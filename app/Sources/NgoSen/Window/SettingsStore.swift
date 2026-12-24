import CField
import Foundation
import SwiftUI

/// One setting of the table, as Rust describes it.
struct SettingSpec: Decodable {
    let name: String
    let number: Bool
    let `default`: String
    let values: [String]
    let label: String
    let choices: [String]
    let examples: [String]
}

/// The stored settings as the window shows them. Which settings exist, their values and their
/// words come from Rust; this reads and writes the preferences the input method reads too.
final class SettingsStore: NSObject, ObservableObject {
    private let defaults: UserDefaults
    let specs: [String: SettingSpec]

    /// What every setting means now, by name.
    @Published private(set) var values: [String: String] = [:]
    /// The last change, while it can be undone.
    @Published private(set) var saved: Saved?

    struct Saved: Equatable {
        let name: String
        let label: String
        /// What was stored before; nil when nothing was.
        let before: String?
        let serial: Int
    }

    private var serial = 0

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        let json = String(cString: mnf_settings_table())
        let list = (try? JSONDecoder().decode([SettingSpec].self, from: Data(json.utf8))) ?? []
        specs = Dictionary(uniqueKeysWithValues: list.map { ($0.name, $0) })
        super.init()
        reload()
        // The input menu and `defaults write` change the same values from other processes; the
        // change notification of UserDefaults is only for this one.
        for name in specs.keys { defaults.addObserver(self, forKeyPath: name, options: [], context: nil) }
    }

    deinit {
        for name in specs.keys { defaults.removeObserver(self, forKeyPath: name) }
    }

    override func observeValue(
        forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?, context: UnsafeMutableRawPointer?
    ) {
        DispatchQueue.main.async { self.reload() }
    }

    /// The stored value as text, whatever type it was written with.
    private func stored(_ name: String) -> String? {
        switch defaults.object(forKey: name) {
        case let text as String: return text
        case let number as NSNumber: return number.stringValue
        default: return nil
        }
    }

    func reload() {
        var all: [String: String] = [:]
        for name in specs.keys {
            let raw = stored(name)
            all[name] = raw.withCString { mnf_setting_meaning(name, $0) }.map { String(cString: $0) } ?? specs[name]?.default
        }
        if all != values { values = all }
    }

    func value(_ name: String) -> String { values[name] ?? specs[name]?.default ?? "" }

    private func write(_ name: String, _ value: String?) {
        guard let spec = specs[name] else { return }
        if let value {
            if spec.number, let number = Int(value) { defaults.set(number, forKey: name) } else { defaults.set(value, forKey: name) }
        } else {
            defaults.removeObject(forKey: name)
        }
        reload()
    }

    func set(_ name: String, to value: String) {
        // What is stored now, not what was last shown.
        reload()
        guard let spec = specs[name], spec.values.contains(value), value != self.value(name) else { return }
        let before = stored(name)
        write(name, value)
        serial += 1
        saved = Saved(name: name, label: spec.label, before: before, serial: serial)
    }

    func undo() {
        guard let last = saved else { return }
        write(last.name, last.before)
        saved = nil
    }

    /// The message leaves by itself; a newer one is not taken away by an older timer.
    func dismiss(_ serial: Int) {
        if saved?.serial == serial { saved = nil }
    }

    func choice(_ name: String) -> Binding<String> {
        Binding(get: { self.value(name) }, set: { self.set(name, to: $0) })
    }

    func toggle(_ name: String) -> Binding<Bool> {
        Binding(get: { self.value(name) == "1" }, set: { self.set(name, to: $0 ? "1" : "0") })
    }
}

private extension Optional where Wrapped == String {
    /// Calls `body` with a C string, or with nil when there is no text.
    func withCString<R>(_ body: (UnsafePointer<CChar>?) -> R) -> R {
        switch self {
        case .some(let text): return text.withCString { body($0) }
        case .none: return body(nil)
        }
    }
}

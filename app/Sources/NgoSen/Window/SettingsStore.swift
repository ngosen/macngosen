import CField
import Foundation
import SwiftUI

/// One thing on a page, as Rust describes it.
struct PageItem: Decodable, Identifiable {
    let kind: String
    var name: String?
    var label: String?
    var help: String?
    var example: String?
    var enabled: Bool?
    var value: String?
    var values: [String]?
    var choices: [String]?
    var text: String?

    var id: String { name ?? label ?? text ?? kind }
}

struct PageSection: Decodable, Identifiable {
    let title: String
    let items: [PageItem]
    var id: String { title + (items.first?.id ?? "") }
}

struct PageSpec: Decodable, Identifiable {
    let title: String
    let sections: [PageSection]
    var id: String { title }
}

/// The stored settings as the window shows them. What is on each page comes from Rust; this reads
/// and writes the preferences the input method reads too.
final class SettingsStore: NSObject, ObservableObject {
    private let defaults = Stored.defaults

    /// The pages for what is stored now.
    @Published private(set) var pages: [PageSpec] = []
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
    private var shown = "\u{0}"

    override init() {
        super.init()
        reload()
        // The input menu and `defaults write` change the same values from other processes; the
        // change notification of UserDefaults is only for this one.
        for name in Stored.numbers.keys { defaults.addObserver(self, forKeyPath: name, options: [], context: nil) }
    }

    deinit {
        for name in Stored.numbers.keys { defaults.removeObserver(self, forKeyPath: name) }
    }

    override func observeValue(
        forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?, context: UnsafeMutableRawPointer?
    ) {
        DispatchQueue.main.async { self.reload() }
    }

    func reload() {
        let lines = Stored.lines()
        if lines == shown { return }
        shown = lines
        guard let raw = mnf_settings_pages(lines) else { return }
        defer { mnf_string_free(raw) }
        pages = (try? JSONDecoder().decode([PageSpec].self, from: Data(String(cString: raw).utf8))) ?? []
    }

    private func item(_ name: String) -> PageItem? {
        pages.lazy.flatMap(\.sections).flatMap(\.items).first { $0.name == name }
    }

    func set(_ name: String, to value: String) {
        // What is stored now, not what was last shown.
        reload()
        guard let item = item(name), item.values?.contains(value) == true, value != item.value else { return }
        let before = Stored.text(name)
        Stored.write(name, value)
        reload()
        serial += 1
        saved = Saved(name: name, label: item.label ?? name, before: before, serial: serial)
    }

    func undo() {
        guard let last = saved else { return }
        Stored.write(last.name, last.before)
        reload()
        saved = nil
    }

    /// The message leaves by itself; a newer one is not taken away by an older timer.
    func dismiss(_ serial: Int) {
        if saved?.serial == serial { saved = nil }
    }

    func choice(_ item: PageItem) -> Binding<String> {
        Binding(get: { item.value ?? "" }, set: { self.set(item.name ?? "", to: $0) })
    }

    func toggle(_ item: PageItem) -> Binding<Bool> {
        Binding(get: { item.value == "1" }, set: { self.set(item.name ?? "", to: $0 ? "1" : "0") })
    }
}

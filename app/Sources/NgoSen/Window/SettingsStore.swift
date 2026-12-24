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
        let text: String
        let serial: Int
        var undoes = true
        /// Seconds it stays; nil until the next change.
        var stays: Double? = 5
    }

    /// The rules of single apps.
    @Published private(set) var rules: [Stored.Rule] = []
    /// Puts back what the last change replaced.
    private var undoLast: (() -> Void)?
    /// Counts the reloads that found something changed.
    @Published private(set) var stamp = 0

    private var serial = 0
    /// What the pages were last built from; nil before the first time, when nothing stored is
    /// still something to show.
    private var shown: String?

    override init() {
        super.init()
        reload()
        // The input menu and `defaults write` change the same values from other processes; the
        // change notification of UserDefaults is only for this one.
        for name in watched { defaults.addObserver(self, forKeyPath: name, options: [], context: nil) }
    }

    private var watched: [String] { Stored.numbers.keys + [Stored.rulesKey] }

    deinit {
        for name in watched { defaults.removeObserver(self, forKeyPath: name) }
    }

    override func observeValue(
        forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?, context: UnsafeMutableRawPointer?
    ) {
        DispatchQueue.main.async { self.reload() }
    }

    func reload() {
        let lines = Stored.lines(), rules = Stored.rules()
        if lines + "\u{0}" + rules == shown { return }
        shown = lines + "\u{0}" + rules
        stamp += 1
        self.rules = Stored.ruleList()
        guard let raw = mnf_settings_pages(lines) else { return }
        defer { mnf_string_free(raw) }
        pages = (try? JSONDecoder().decode([PageSpec].self, from: Data(String(cString: raw).utf8))) ?? []
    }

    /// Shows "Đã lưu …" for a change just made; `undo` puts back what it replaced.
    private func made(_ label: String, undo: @escaping () -> Void) {
        reload()
        serial += 1
        undoLast = undo
        saved = Saved(text: "Đã lưu “\(label)”.", serial: serial)
    }

    /// Changes one thing of an application's own settings, or adds the application.
    func setRule(of app: String, name: String, off: Bool? = nil, method: String? = nil) {
        let before = Stored.rules()
        Stored.changeRule(of: app, name: name, off: off, method: method, keepEmpty: true)
        if Stored.rules() != before { made(name) { Stored.write(rules: before) } }
    }

    func removeRule(of app: String, name: String) {
        let before = Stored.rules()
        Stored.removeRule(of: app)
        if Stored.rules() != before { made(name) { Stored.write(rules: before) } }
    }

    /// Says something that is not a single setting saved.
    private func say(_ text: String, undo: (() -> Void)? = nil) {
        reload()
        serial += 1
        undoLast = undo
        // What replaced everything stays until it is read; the way back goes with it.
        saved = Saved(text: text, serial: serial, undoes: undo != nil, stays: undo == nil ? 10 : nil)
    }

    func backup(to file: URL) {
        let made = ISO8601DateFormatter.string(
            from: Date(), timeZone: .current, formatOptions: [.withFullDate, .withTime, .withColonSeparatorInTime, .withDashSeparatorInDate])
        guard let raw = mnf_backup(Stored.state(), made) else {
            return say("Chưa sao lưu: có phần cài đặt không đọc được. Thử lại sau.")
        }
        defer { mnf_string_free(raw) }
        do {
            try Data(String(cString: raw).utf8).write(to: file, options: .atomic)
            say("Đã sao lưu ra “\(file.lastPathComponent)”.")
        } catch {
            say("Không ghi được tệp này. Thử lưu vào thư mục khác.")
        }
    }

    func restore(from file: URL) {
        let name = file.lastPathComponent
        // The size is asked first: a file that is no backup is not read whole.
        let size = (try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        guard size <= 64 * 1024 * 1024 else {
            return say("Tệp “\(name)” quá lớn để là tệp sao lưu của Ngó Sen. Chưa đổi gì.")
        }
        guard let bytes = try? Data(contentsOf: file) else { return say("Không đọc được tệp “\(name)”. Chưa đổi gì.") }
        let before = Stored.state()
        let raw = bytes.withUnsafeBytes { mnf_restore(before, $0.bindMemory(to: UInt8.self).baseAddress, bytes.count, name) }
        guard let raw else { return }
        defer { mnf_string_free(raw) }
        let parts = String(cString: raw).split(separator: "\n", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 3, parts[0] == "ok" else { return say(parts.count > 1 ? parts[1] : "Không khôi phục được.") }
        if parts[2] == before { return say(parts[1]) }
        Stored.write(state: parts[2])
        say(parts[1]) { Stored.write(state: before) }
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
        made(item.label ?? name) { Stored.write(name, before) }
    }

    func undo() {
        undoLast?()
        undoLast = nil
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

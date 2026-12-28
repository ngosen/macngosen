import CField
import Foundation
import Carbon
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
    /// The table of abbreviations, a line each.
    @Published private(set) var macros = ""
    /// The user's own words, a line each, and the stored settings they were read with.
    @Published private(set) var words = ""
    /// The newer version that is out, if any, and whether the user wants to know.
    @Published private(set) var newer: String?
    @Published private(set) var tellsNewer = true
    private var settings = ""
    /// Puts back what the last change replaced.
    private var undoLast: (() -> Void)?
    /// What the undo just made has to say.
    private var undone: String?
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

    private var watched: [String] { Stored.numbers.keys + [Stored.rulesKey, Stored.macrosKey, Stored.templatesKey, UpdateCheck.latestKey] }

    deinit {
        for name in watched { defaults.removeObserver(self, forKeyPath: name) }
    }

    override func observeValue(
        forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?, context: UnsafeMutableRawPointer?
    ) {
        DispatchQueue.main.async { self.reload() }
    }

    func reload() {
        newer = UpdateCheck.offered
        tellsNewer = UpdateCheck.on
        let lines = Stored.lines(), rules = Stored.rules(), table = Stored.macros(), mine = Stored.words()
        let all = [lines, rules, table, mine].joined(separator: "\u{0}")
        if all == shown { return }
        shown = all
        macros = table
        words = mine
        settings = lines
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

    func setRule(of app: String, name: String, charset: String) {
        let before = Stored.rules()
        Stored.changeRule(of: app, name: name, charset: charset)
        if Stored.rules() != before { made(name) { Stored.write(rules: before) } }
    }

    func removeRule(of app: String, name: String) {
        let before = Stored.rules()
        Stored.removeRule(of: app)
        if Stored.rules() != before { made(name) { Stored.write(rules: before) } }
    }

    /// Says something that is not a single setting saved.
    private func say(_ text: String, stays: Double? = 10, undo: (() -> Void)? = nil) {
        reload()
        serial += 1
        undoLast = undo
        saved = Saved(text: text, serial: serial, undoes: undo != nil, stays: stays)
    }

    /// What the fields over the table of abbreviations show.
    struct MacroView: Decodable {
        struct Row: Decodable, Identifiable {
            let key: String
            let text: String
            /// The first line with something on it, and how many there are.
            let line: String
            let lines: Int
            var id: String { key }
        }
        var button = "Thêm"
        var usable = false
        var hint = ""
        /// The abbreviation typed is that of a text of several lines, which has its own sheet.
        var template: String?
        var count = 0
        var rows: [Row] = []
    }

    func macroView(editing: String?, key: String, text: String, wanted: String) -> MacroView {
        guard let raw = mnf_macro_view(macros, editing, key, text, wanted) else { return MacroView() }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode(MacroView.self, from: Data(String(cString: raw).utf8))) ?? MacroView()
    }

    /// Stores a table Rust gave with what to say first, a line break, then the table.
    private func took(_ raw: UnsafeMutablePointer<CChar>?) -> Bool {
        guard let raw else { return false }
        defer { mnf_string_free(raw) }
        let parts = String(cString: raw).split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
        let before = Stored.macros()
        Stored.write(macros: parts.count > 1 ? parts[1] : "")
        say(parts[0], stays: 5) { Stored.write(macros: before) }
        return true
    }

    func putMacro(editing: String?, key: String, text: String) -> Bool {
        took(mnf_macro_put(Stored.macros(), editing, key, text))
    }

    /// What the sheet of a template shows.
    struct TemplateView: Decodable {
        var usable = false
        var changed = false
        var problem = ""
        var in_key = false
        var size = ""
    }

    /// `opened`: the abbreviation of the template open, nil for a new one.
    func templateView(opened: String?, key: String, text: String) -> TemplateView {
        guard let raw = mnf_template_view(macros, opened, key, text) else { return TemplateView() }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode(TemplateView.self, from: Data(String(cString: raw).utf8))) ?? TemplateView()
    }

    func putTemplate(opened: String?, key: String, text: String) -> Bool {
        took(mnf_template_put(Stored.macros(), opened, key, text))
    }

    /// The input method has told that it does not hold the permission a template is written with.
    var lacksAccessibility: Bool { Stored.defaults.object(forKey: Stored.accessibilityKey) as? Bool == false }

    func removeMacro(_ key: String) {
        _ = took(mnf_macro_without(Stored.macros(), key))
    }

    /// What the box over the user's own words shows.
    struct MineView: Decodable {
        var usable = false
        var hint = ""
        var count = 0
        var words: [String] = []
    }

    func mineView(typed: String) -> MineView {
        guard let raw = mnf_mine_view(settings, words, typed) else { return MineView() }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode(MineView.self, from: Data(String(cString: raw).utf8))) ?? MineView()
    }

    /// Stores the words Rust gave with what to say first, a line break, then the words.
    private func tookWords(_ raw: UnsafeMutablePointer<CChar>?) -> Bool {
        guard let raw else { return false }
        defer { mnf_string_free(raw) }
        let parts = String(cString: raw).split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
        let before = Stored.words()
        Stored.write(words: parts.count > 1 ? parts[1] : "")
        say(parts[0], stays: 5) { Stored.write(words: before) }
        return true
    }

    func addWord(_ typed: String) -> Bool {
        tookWords(mnf_mine_put(Stored.words(), typed))
    }

    func removeWord(_ word: String) {
        _ = tookWords(mnf_mine_without(Stored.words(), word))
    }

    /// The new words the word store learned.
    struct LearnedView: Decodable {
        var line = ""
        var count = 0
        var words: [String] = []
    }

    /// Opens a store of its own for the call: tens of milliseconds, so not at every redraw.
    func learnedView(wanted: String) -> LearnedView {
        let (table, names) = (Stored.shipped("diacritics.timsen"), Stored.shipped("diacritics.names"))
        guard let raw = mnf_learned_view(table, names, Stored.learnedFile, wanted) else { return LearnedView() }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode(LearnedView.self, from: Data(String(cString: raw).utf8))) ?? LearnedView()
    }

    /// Forgets one learned word, or all of them. Not undone: the word is learned again when typed.
    func forgetLearned(_ word: String?) {
        let (table, names) = (Stored.shipped("diacritics.timsen"), Stored.shipped("diacritics.names"))
        guard let raw = mnf_learned_forget(table, names, Stored.learnedFile, word) else { return }
        defer { mnf_string_free(raw) }
        say(String(cString: raw), stays: 5)
    }

    /// The machine check, as Rust words it.
    struct Checks: Decodable {
        struct Row: Decodable, Identifiable {
            let kind: String
            let title: String
            let detail: String
            var id: String { title }
        }
        var title = ""
        var help = ""
        var checks: [Row] = []
    }

    /// What the check looks at, a line each: gathered here, judged in Rust.
    private func facts() -> String {
        let id = Bundle.main.bundleIdentifier ?? ""
        let own = id.hasSuffix(SettingsWindow.suffix) ? String(id.dropLast(SettingsWindow.suffix.count)) : id
        let filter = [kTISPropertyBundleID as String: own] as CFDictionary
        let listed = (TISCreateInputSourceList(filter, false)?.takeRetainedValue() as? [TISInputSource])?.isEmpty == false
        let running = Set(NSWorkspace.shared.runningApplications.compactMap(\.bundleIdentifier))
        let others = Set(Self.otherTools.filter { running.contains($0.key) }.values).sorted().joined(separator: ", ")
        let granted = Stored.defaults.object(forKey: Stored.accessibilityKey) as? Bool
        let count = { (text: String) in text.split(separator: "\n").count }
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "?"
        return [
            "listed\t\(listed ? 1 : 0)", "others\t\(others)",
            "table\t\(Stored.shipped("diacritics.timsen") == nil ? 0 : 1)",
            "vietnamese\t\(Settings.vietnamese ? 1 : 0)",
            "accessibility\t\(granted.map { $0 ? "1" : "0" } ?? "")",
            "secure\t\(IsSecureEventInputEnabled() ? 1 : 0)",
            "version\t\(version)", "macos\t\(ProcessInfo.processInfo.operatingSystemVersionString), \(Self.chip)",
            "macros\t\(count(Stored.macros()))", "words\t\(count(Stored.words()))", "rules\t\(count(Stored.rules()))",
        ].joined(separator: "\n") + "\n"
    }

    /// Other programs that add Vietnamese marks: two at once spoil each other's words.
    private static let otherTools = [
        "com.tuyenmai.openkey": "OpenKey", "com.tuyenmai.evkey": "EVKey", "org.tuyenmai.evkey": "EVKey",
        "com.trankynam.GoTiengViet": "GoTiengViet", "com.khaphan.gonhanh": "GoNhanh", "org.gonhanh.GoNhanh": "GoNhanh",
        "com.xkey.XKey": "XKey", "com.viettelex.VietTelex": "VietTelex", "com.vielotus.inputmethod.VieLotus": "VieLotus",
    ]

    #if arch(x86_64)
        private static let chip = "Intel"
    #else
        private static let chip = "Apple silicon"
    #endif

    func checks() -> Checks {
        guard let raw = mnf_checks(facts()) else { return Checks() }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode(Checks.self, from: Data(String(cString: raw).utf8))) ?? Checks()
    }

    func copyMachineInfo() {
        guard let raw = mnf_machine_info(facts(), Stored.lines()) else { return }
        defer { mnf_string_free(raw) }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(String(cString: raw), forType: .string)
        say("Đã chép thông tin máy. Dán vào thư hoặc báo lỗi gửi Ngó Sen.", stays: 5)
    }

    /// Saves what the input method logged in the last minutes: events, never text typed. The
    /// machine and the settings come first, so that one file is enough for a report.
    func saveLog(to file: URL) {
        let raw = mnf_machine_info(facts(), Stored.lines())
        let machine = raw.map { String(cString: $0) } ?? ""
        mnf_string_free(raw)
        DispatchQueue.global(qos: .userInitiated).async {
            let show = Process()
            show.executableURL = URL(fileURLWithPath: "/usr/bin/log")
            // Only what the input method logs itself: lines of macOS about it are not ours to vouch for.
            let ours = "process == \"NgoSen\" AND subsystem == \"io.github.ngosen.inputmethod\""
            show.arguments = ["show", "--last", "15m", "--style", "compact", "--predicate", ours]
            let pipe = Pipe()
            show.standardOutput = pipe
            show.standardError = FileHandle.nullDevice
            var wrote = false
            if (try? show.run()) != nil {
                let data = pipe.fileHandleForReading.readDataToEndOfFile()
                show.waitUntilExit()
                wrote = show.terminationStatus == 0 && (try? (Data((machine + "\n\n").utf8) + data).write(to: file)) != nil
            }
            DispatchQueue.main.async {
                self.say(wrote ? "Đã lưu nhật ký gõ vào “\(file.lastPathComponent)”." : "Không lưu được nhật ký gõ.", stays: 5)
            }
        }
    }

    func importMacros(from file: URL) {
        let name = file.lastPathComponent
        guard let bytes = try? Data(contentsOf: file) else { return say("Không đọc được tệp “\(name)”. Chưa đổi gì.") }
        let before = Stored.macros()
        let raw = bytes.withUnsafeBytes { mnf_macro_import(before, $0.bindMemory(to: UInt8.self).baseAddress, bytes.count, name) }
        guard let raw else { return }
        defer { mnf_string_free(raw) }
        let parts = String(cString: raw).split(separator: "\n", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 3, parts[0] == "ok" else { return say(parts.count > 1 ? parts[1] : "Không đọc được tệp này.") }
        if parts[2] == before { return say(parts[1]) }
        Stored.write(macros: parts[2])
        say(parts[1], stays: nil) { Stored.write(macros: before) }
    }

    /// A chat abbreviation of the core's list.
    struct ChatRow: Decodable, Identifiable {
        let key: String
        let text: String
        let kept: Bool
        var id: String { key }
    }

    /// Counts the changes to the kept ones: they live in a file, which nothing reports.
    @Published private(set) var chatStamp = 0

    func chatRows() -> [ChatRow] {
        guard let raw = mnf_chat_list(Stored.chatFile) else { return [] }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode([ChatRow].self, from: Data(String(cString: raw).utf8))) ?? []
    }

    func keepChat(_ key: String, _ keep: Bool) {
        guard mnf_chat_keep(Stored.chatFile, key, keep ? 1 : 0) == 1 else {
            return say("Không ghi được danh sách chữ viết tắt. Thử lại sau.")
        }
        chatStamp += 1
        say(keep ? "“\(key)” sẽ để nguyên như gõ." : "“\(key)” sẽ bung lại.", stays: 5) {
            _ = mnf_chat_keep(Stored.chatFile, key, keep ? 0 : 1)
            self.chatStamp += 1
        }
    }

    func exportMacros(to file: URL, unikey: Bool) {
        guard let raw = mnf_macro_file(Stored.macros(), unikey ? 1 : 0) else { return }
        defer { mnf_string_free(raw) }
        do {
            try Data(String(cString: raw).utf8).write(to: file, options: .atomic)
            say("Đã xuất bảng gõ tắt ra “\(file.lastPathComponent)”.")
        } catch {
            say("Không ghi được tệp này. Thử lưu vào thư mục khác.")
        }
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
        say(parts[1], stays: nil) { [weak self] in self?.undoRestore(before: before, restored: parts[2]) }
    }

    /// Settings changed since the restore stay as they are.
    private func undoRestore(before: String, restored: String) {
        guard let raw = mnf_undo_restore(before, restored, Stored.state()) else {
            return undone = "Chưa hoàn tác được. Mọi thứ vẫn như trước."
        }
        defer { mnf_string_free(raw) }
        let parts = String(cString: raw).split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 2 else { return }
        Stored.write(state: parts[1])
        undone = parts[0]
    }

    private func item(_ name: String) -> PageItem? {
        pages.lazy.flatMap(\.sections).flatMap(\.items).first { $0.name == name }
    }

    func set(_ name: String, to value: String) {
        // What is stored now, not what was last shown.
        reload()
        guard let item = item(name), item.values?.contains(value) == true, value != item.value else { return }
        // One switch may be stored in two values: Rust says which.
        guard let raw = mnf_setting_change(settings, name, value) else { return }
        defer { mnf_string_free(raw) }
        let changes = String(cString: raw).split(separator: "\n").map { $0.split(separator: "\t", maxSplits: 1).map(String.init) }
        let before = changes.map { ($0[0], Stored.text($0[0])) }
        for change in changes { Stored.write(change[0], change.count > 1 ? change[1] : nil) }
        made(item.label ?? name) { for (name, value) in before { Stored.write(name, value) } }
    }

    /// Switched off, what was found is forgotten too.
    func tellNewer(_ on: Bool) {
        guard on != UpdateCheck.on else { return }
        let before = Stored.text(UpdateCheck.key)
        Stored.write(UpdateCheck.key, on ? "1" : "0")
        if !on { UpdateCheck.forget() }
        made("Báo khi có bản mới") { Stored.write(UpdateCheck.key, before) }
    }

    func undo() {
        undoLast?()
        undoLast = nil
        reload()
        saved = nil
        if let text = undone { say(text, stays: 5) }
        undone = nil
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

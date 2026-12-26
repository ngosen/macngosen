import AppKit
import CField

/// What the user chose in the menu. Which names are valid is decided in
/// Rust; this only stores and shows them.
enum Settings {
    static let methods = ["Telex", "VNI", "Telex + VNI"]
    private static let methodKey = "InputMethod"
    // The names of the table shared with Linux and Windows.
    private static let toneKey = "ModernStyle"
    static let plainKey = "PlainApps"
    static let vietnameseKey = "Vietnamese"
    static let switchKey = "SwitchKey"

    /// Whether Vietnamese is typed; if not, keys go through as they are.
    static var vietnamese: Bool { Stored.meaning(vietnameseKey) == "1" }

    static func toggleVietnamese() { Stored.write(vietnameseKey, vietnamese ? "0" : "1") }

    /// The input method in use, as Rust answered.
    private(set) static var method = 0

    static var modernTone: Bool { Stored.meaning(toneKey) == "1" }

    private static var applied: String?
    /// The application the engine was last set up for is switched off by its rule.
    private static var ruleOff = false

    /// Hands the stored choices for the application `bundle` to the engine when they are not the
    /// ones it has. Asked at every key: the choice can also be made from outside, in the settings
    /// window or with `defaults write`.
    static func refresh(for bundle: String) {
        let lines = Stored.lines(), rules = Stored.rules()
        MacroWatch.shared.refresh(with: lines)
        let all = lines + "\u{0}" + rules + "\u{0}" + bundle
        if applied == all { return }
        applied = all
        let answer = mnf_settings_app(lines, rules, bundle)
        method = Int(answer & 3)
        ruleOff = answer & 128 != 0
    }

    /// In an application with an input method of its own, the choice is that application's.
    static func choose(method index: Int, in bundle: String) {
        guard methods.indices.contains(index) else { return }
        if !bundle.isEmpty, Stored.rule(of: bundle)?.method.isEmpty == false {
            Stored.changeRule(of: bundle, name: name(of: bundle), method: methods[index])
        } else {
            UserDefaults.standard.set(methods[index], forKey: methodKey)
        }
        refresh(for: bundle)
    }

    static func toggleModernTone() {
        UserDefaults.standard.set(modernTone ? 0 : 1, forKey: toneKey)
    }

    private static var plainList: [String] {
        UserDefaults.standard.stringArray(forKey: plainKey) ?? []
    }

    /// Listed by hand in `PlainApps`, which also takes the beginning of an identifier.
    private static func listed(_ bundle: String) -> Bool {
        let list = plainList
        return !list.isEmpty && mnf_plain_app(list.joined(separator: "\n"), bundle) == 1
    }

    static func isOff(in bundle: String) -> Bool {
        refresh(for: bundle)
        return ruleOff || listed(bundle)
    }

    static func toggleOff(in bundle: String) {
        guard !bundle.isEmpty else { return }
        if listed(bundle) {
            // Every entry that names the application goes, also one that names it by its beginning.
            var list = plainList
            list.removeAll { mnf_plain_app($0, bundle) == 1 }
            UserDefaults.standard.set(list, forKey: plainKey)
            if ruleOff { Stored.changeRule(of: bundle, name: name(of: bundle), off: false) }
        } else {
            Stored.changeRule(of: bundle, name: name(of: bundle), off: !ruleOff)
        }
        refresh(for: bundle)
    }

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

    /// The table of abbreviations: a line each, the abbreviation, a tab and its text.
    static let macrosKey = "MacroTable"

    static func macros() -> String {
        (defaults.stringArray(forKey: macrosKey) ?? []).filter { !$0.contains("\n") }.map { $0 + "\n" }.joined()
    }

    static func write(macros: String) {
        let lines = macros.split(separator: "\n").map(String.init)
        if lines.isEmpty { defaults.removeObject(forKey: macrosKey) } else { defaults.set(lines, forKey: macrosKey) }
    }

    /// The user's own words, in the name Ngó Sen on Windows stores them under.
    static let wordsKey = "DictionaryWords"

    static func words() -> String {
        (defaults.stringArray(forKey: wordsKey) ?? []).filter { !$0.contains("\n") }.map { $0 + "\n" }.joined()
    }

    static func write(words: String) {
        let lines = words.split(separator: "\n").map(String.init)
        if lines.isEmpty { defaults.removeObject(forKey: wordsKey) } else { defaults.set(lines, forKey: wordsKey) }
    }

    /// Where the chat abbreviations kept as typed are counted: a file the input method and the
    /// settings window share, in the format of Ngó Sen on Windows.
    static let chatFile: String = {
        let id = Bundle.main.bundleIdentifier ?? "NgoSen"
        let name = id.hasSuffix(SettingsWindow.suffix) ? String(id.dropLast(SettingsWindow.suffix.count)) : id
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        let folder = base.appendingPathComponent(name)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent("chat-shorthand.tsv").path
    }()

    /// What the word store learned, beside the chat abbreviations' file.
    static let learnedFile = URL(fileURLWithPath: chatFile).deletingLastPathComponent().appendingPathComponent("learned-diacritics").path

    /// The table and the names list of the word store, shipped in the input method's bundle.
    static func shipped(_ name: String) -> String? {
        if let here = Bundle.main.url(forResource: name, withExtension: nil) { return here.path }
        // The settings window runs from Contents/Helpers/<helper>.app of the input method.
        let outer = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Resources").appendingPathComponent(name)
        return FileManager.default.fileExists(atPath: outer.path) ? outer.path : nil
    }

    private static func kept() -> String {
        guard let raw = mnf_chat_kept(chatFile) else { return "" }
        defer { mnf_string_free(raw) }
        return String(cString: raw)
    }
    /// What is the Mac's own and no part of a backup.
    private static let own: Set<String> = ["AskedAccessibility", "PlainApps", accessibilityKey, Settings.vietnameseKey, Settings.switchKey]

    /// Whether the input method may control other applications, as it last saw: the settings
    /// window is another program and cannot ask for it.
    static let accessibilityKey = "StatusAccessibility"

    static func note(accessibility granted: Bool) {
        if defaults.object(forKey: accessibilityKey) as? Bool != granted { defaults.set(granted, forKey: accessibilityKey) }
    }

    private static var domain: [String: Any] {
        let id = Bundle.main.bundleIdentifier ?? ""
        let name = id.hasSuffix(SettingsWindow.suffix) ? String(id.dropLast(SettingsWindow.suffix.count)) : id
        defaults.synchronize()
        return (UserDefaults.standard.persistentDomain(forName: name) ?? [:])
            .filter { !own.contains($0.key) && !$0.key.hasPrefix("NS") && !$0.key.hasPrefix("Apple") }
    }

    /// Everything stored, as the backup code in Rust takes it.
    static func state() -> String {
        var all = ""
        let plain = { (text: String) in !text.contains(where: { $0 == "\n" || $0 == "\t" }) }
        for (name, value) in domain.sorted(by: { $0.key < $1.key }) {
            switch value {
            case let items as [String]:
                for item in items where !item.contains("\n") { all += "l\t\(name)\t\(item)\n" }
            case let text as String where plain(text):
                all += "v\t\(name)\ttext\t\(text)\n"
            case let number as NSNumber:
                all += "v\t\(name)\tnumber\t\(number.intValue)\n"
            default: break
            }
        }
        for key in kept().split(separator: "\n") { all += "k\t\(key)\n" }
        return all
    }

    /// Stores `state` in place of what is stored now.
    static func write(state: String) {
        var values: [String: Any] = [:], lists: [String: [String]] = [:], kept = ""
        for line in state.split(separator: "\n") {
            let parts = line.split(separator: "\t", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
            if parts.count == 2, parts[0] == "k" { kept += parts[1] + "\n" }
            guard parts.count == 3 else { continue }
            if parts[0] == "l" { lists[parts[1], default: []].append(parts[2]) }
            let value = parts[2].split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
            guard parts[0] == "v", value.count == 2 else { continue }
            values[parts[1]] = value[0] == "number" ? (Int(value[1]) ?? 0) as Any : value[1] as Any
        }
        values.merge(lists) { _, list in list }
        for name in domain.keys where values[name] == nil { defaults.removeObject(forKey: name) }
        for (name, value) in values where !own.contains(name) { defaults.set(value, forKey: name) }
        _ = mnf_chat_set_kept(chatFile, kept)
    }

    /// The rules of single apps, a line each, as Ngó Sen on Windows keeps them.
    static let rulesKey = "AppRules"

    static func rules() -> String {
        (defaults.stringArray(forKey: rulesKey) ?? []).map { $0 + "\n" }.joined()
    }

    static func write(rules: String) {
        let lines = rules.split(separator: "\n").map(String.init)
        if lines.isEmpty { defaults.removeObject(forKey: rulesKey) } else { defaults.set(lines, forKey: rulesKey) }
    }

    struct Rule: Decodable, Identifiable {
        let app: String
        let name: String
        let off: Bool
        let method: String
        let charset: String
        let summary: String
        var id: String { app }
    }

    static func changeRule(of bundle: String, name: String, charset: String) {
        guard let changed = mnf_rules_charset(rules(), bundle, name, charset, 1) else { return }
        defer { mnf_string_free(changed) }
        write(rules: String(cString: changed))
    }

    static func ruleList() -> [Rule] {
        guard let raw = mnf_rules_json(rules()) else { return [] }
        defer { mnf_string_free(raw) }
        return (try? JSONDecoder().decode([Rule].self, from: Data(String(cString: raw).utf8))) ?? []
    }

    static func rule(of bundle: String) -> Rule? {
        ruleList().first { $0.app == bundle.lowercased() }
    }

    /// Changes one thing of an application's rule; nil leaves it. The window keeps a rule that
    /// says nothing, the menu does not.
    static func changeRule(of bundle: String, name: String, off: Bool? = nil, method: String? = nil, keepEmpty: Bool = false) {
        let flag: Int8 = off.map { $0 ? 1 : 0 } ?? -1
        let changed: UnsafeMutablePointer<CChar>?
        if let method {
            changed = method.withCString { mnf_rules_set(rules(), bundle, name, flag, $0, keepEmpty ? 1 : 0) }
        } else {
            changed = mnf_rules_set(rules(), bundle, name, flag, nil, keepEmpty ? 1 : 0)
        }
        guard let changed else { return }
        defer { mnf_string_free(changed) }
        write(rules: String(cString: changed))
    }

    static func removeRule(of bundle: String) {
        guard let changed = mnf_rules_removed(rules(), bundle) else { return }
        defer { mnf_string_free(changed) }
        write(rules: String(cString: changed))
    }
}

/// Hands the table of abbreviations and the switch of the chat ones to the engine when they changed. The table can
/// hold two thousand lines, so it is read when told of a change and not at every key.
final class MacroWatch: NSObject {
    static let shared = MacroWatch()
    private var stale = true
    private var read = Date.distantPast
    private var given: String?

    override private init() {
        super.init()
        Stored.defaults.addObserver(self, forKeyPath: Stored.macrosKey, options: [], context: nil)
        Stored.defaults.addObserver(self, forKeyPath: Stored.wordsKey, options: [], context: nil)
    }

    override func observeValue(
        forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?, context: UnsafeMutableRawPointer?
    ) {
        DispatchQueue.main.async { self.stale = true }
    }

    /// `lines`: the stored settings, which switch the table on and off.
    func refresh(with lines: String) {
        // A change the notification did not bring is still seen within seconds.
        if !stale, given == lines, Date().timeIntervalSince(read) < 3 { return }
        (stale, given, read) = (false, lines, Date())
        mnf_macros(lines, Stored.macros())
        mnf_chat(lines, Stored.chatFile)
        mnf_words(lines, Stored.words())
        mnf_guess(lines, Stored.shipped("diacritics.timsen"), Stored.shipped("diacritics.names"), Stored.learnedFile)
    }
}

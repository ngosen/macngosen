import CoreGraphics
import Foundation

// `--vni`: the input method types VNI for the run, and the modes that know
// VNI cases type those. The user's choice is put back at the end.
enum Method {
    static let vni = CommandLine.arguments.contains("--vni")

    private static let key = "InputMethod" as CFString
    private static let domain = inputMethod as CFString
    private static var before: CFPropertyList?
    private static var touched = false

    static func begin() {
        guard vni, !touched else { return }
        before = CFPreferencesCopyAppValue(key, domain)
        touched = true
        CFPreferencesSetAppValue(key, "VNI" as CFString, domain)
        CFPreferencesAppSynchronize(domain)
        // The input method learns of it from the preferences service.
        usleep(700_000)
    }

    static func end() {
        guard touched else { return }
        CFPreferencesSetAppValue(key, before, domain)
        CFPreferencesAppSynchronize(domain)
        touched = false
    }
}

// `--capitals`, `--pairs`: settings switched on for the run, whose cases are
// typed. What was stored is put back at the end.
final class Switched {
    let on: Bool
    private let keys: [CFString]
    private let values: [CFPropertyList]
    private let domain = inputMethod as CFString
    private var before: [CFPropertyList?] = []
    private var touched = false

    init(_ flag: String, _ keys: [String], values: [CFPropertyList]? = nil) {
        on = CommandLine.arguments.contains(flag)
        self.keys = keys.map { $0 as CFString }
        self.values = values ?? keys.map { _ in 1 as CFNumber }
    }

    func begin() {
        guard on, !touched else { return }
        before = keys.map { CFPreferencesCopyAppValue($0, domain) }
        touched = true
        for (key, value) in zip(keys, values) { CFPreferencesSetAppValue(key, value, domain) }
        CFPreferencesAppSynchronize(domain)
        // The input method learns of it from the preferences service.
        usleep(700_000)
    }

    func end() {
        guard touched else { return }
        for (key, value) in zip(keys, before) { CFPreferencesSetAppValue(key, value, domain) }
        CFPreferencesAppSynchronize(domain)
        touched = false
    }
}

let Capitals = Switched("--capitals", ["AutoCapitalizeAfterPunctuation"])
let Pairs = Switched("--pairs", ["DoubleSpaceToPeriod", "DoubleHyphenToEmDash"])

// A table of the run's own: abbreviations with a digit, with a symbol, and a plain one.
let Macros = Switched(
    "--macros", ["Macros", "MacroTable"],
    values: [1 as CFNumber, ["a1\tmột", ">=\t≥", "vn\tViệt Nam"] as CFArray])
let Chat = Switched("--chat", ["ChatShorthand"])
// Learning is off for the run: its words are not the user's.
let Guess = Switched(
    "--guess", ["FixTypos", "GuessDiacritics", "LearnDiacritics"],
    values: [1 as CFNumber, 1 as CFNumber, 0 as CFNumber])
// The run starts in Vietnamese whatever the user left it in; `--language-tap` switches with
// Option and Shift instead of Option+Z.
let languageTap = CommandLine.arguments.contains("--language-tap")
let Language = Switched(
    languageTap ? "--language-tap" : "--language", ["Vietnamese", "SwitchKey"],
    values: [1 as CFNumber, (languageTap ? "option+shift" : "option+z") as CFString])
let allSwitched = [Capitals, Pairs, Macros, Chat, Guess, Language]

extension Target {
    /// Types `keys`; a `~` in them switches between Vietnamese and English.
    func language(_ keys: String) throws {
        for (at, part) in keys.split(separator: "~", omittingEmptySubsequences: false).enumerated() {
            if at > 0 { try switchLanguage() }
            try line(String(part))
        }
    }

    func switchLanguage() throws {
        try check()
        modifier(58, .maskAlternate, down: true)
        if languageTap {
            modifier(56, [.maskAlternate, .maskShift], down: true)
            guard let up = CGEvent(keyboardEventSource: nil, virtualKey: 56, keyDown: false) else { throw Failure("a key event could not be made") }
            up.type = .flagsChanged
            up.flags = .maskAlternate
            up.post(tap: .cghidEventTap)
            usleep(20_000)
        } else {
            for down in [true, false] {
                let event = CGEvent(keyboardEventSource: nil, virtualKey: 6, keyDown: down)
                event?.flags = .maskAlternate
                event?.post(tap: .cghidEventTap)
                usleep(8_000)
            }
        }
        modifier(58, .maskAlternate, down: false)
        usleep(keyGap)
    }

    /// Types `keys`; a `<` in them is Backspace.
    func option(_ keys: String) throws {
        if Language.on { return try language(keys) }
        for (at, part) in keys.split(separator: "<", omittingEmptySubsequences: false).enumerated() {
            if at > 0 {
                usleep(150_000)
                try key(backspace)
                usleep(150_000)
            }
            try line(String(part))
        }
    }
}

/// What an option types instead of the ordinary cases: a name, keys, the text expected.
/// `field`: which of the fields of a run this is, for cases that must not repeat.
func optionLines(_ field: Int = 0) -> [(String, String, String)]? {
    if Capitals.on { return capitalLines.map { ("capital \($0.0)", $0.1, $0.2) } }
    if Pairs.on { return pairLines.map { ("pair \($0.0)", $0.1, $0.2) } }
    if Macros.on { return macroLines.map { ("abbreviation \($0.0)", $0.1, $0.2) } }
    if Chat.on { return chatLines(field).map { ("chat \($0.0)", $0.1, $0.2) } }
    if Language.on { return languageLines.map { ("language \($0.0)", $0.1, $0.2) } }
    if Guess.on { return guessLines.map { ("guess \($0.0)", $0.1, $0.2) } }
    return nil
}

/// `<` is Backspace. An abbreviation taken back twice is kept as typed from then on, so
/// each field takes back abbreviations of its own, once each.
func chatLines(_ field: Int) -> [(String, String, String)] {
    let (one, two) = [("bsi", "cty"), ("bth", "clb"), ("cx", "hqua")][field % 3]
    return [
        ("written out", "1 ko dc", "1 không dc"),
        ("two in a row", "2 ko dc x", "2 không được x"),
        ("marks around", "3 vieejt ko rooif", "3 việt không rồi"),
        ("taken back", "4 \(one) <", "4 \(one)"),
        ("taken back, then typed on", "5 \(two) < vieejt", "5 \(two) việt"),
    ]
}

/// `<` is Backspace.
let guessLines = [
    ("typo fixed", "xem phmi ", "xem phim "),
    ("marks guessed", "toi di hoc ", "toi đi học "),
    ("fix taken back", "xem phmi <", "xem phmi"),
    ("typed marks stay", "vieejt nam ", "việt nam "),
    ("english stays", "issue ", "issue "),
]

/// `~` switches. Each line ends in Vietnamese, as it began.
let languageLines = [
    ("there and back", "vieejt ~vieejt ~vieejt", "việt vieejt việt"),
    ("in mid-word", "tieengs vie~ejt ~ddaay", "tiếng vieejt đây"),
    ("twice in mid-word", "tieengs ~~nhaf", "tiếng nhà"),
    ("english words", "ddaay ~issue as window ~laf", "đây issue as window là"),
]

let macroLines = [
    ("with a digit", "1 a1 x", "1 một x"),
    ("with a symbol", "2 x >= y", "2 x ≥ y"),
    ("marks around", "3 vieejt a1 rooif", "3 việt một rồi"),
    ("inside a longer run stays", "4 ba1 x", "4 ba1 x"),
    ("of letters", "5 vn x", "5 Việt Nam x"),
]

let pairLines = [
    ("two spaces", "1 xong  rooif", "1 xong. rồi"),
    ("two hyphens", "2 a--b", "2 a\u{2014}b"),
    ("marks around", "3 vieejt  rooif--nhes", "3 việt. rồi\u{2014}nhé"),
    ("single ones stay", "4 a b-c", "4 a b-c"),
    ("three spaces", "5 a   b", "5 a.  b"),
]

/// Each starts with a digit, so the start of the field, which not every
/// application tells, decides nothing.
let capitalLines = [
    ("after a period", "1 xin chaof. banj owi", "1 xin chào. Bạn ơi"),
    ("after a question mark", "2 ddi ddaau? veef nhaf", "2 đi đâu? Về nhà"),
    ("english after a period", "3 ok. issue ", "3 ok. Issue "),
    ("no capital after a comma", "4 a, banj", "4 a, bạn"),
    ("two sentences", "5 mootj. hai. ba", "5 một. Hai. Ba"),
]

/// Sentences every mode types the same way: keys, then the text expected.
/// Digits put the marks; a number stays a number; Telex keys are letters.
let vniLines = [
    ("sentence", "xin cha2o ba5n", "xin chào bạn"),
    ("edits in a row", "tie61ng d9a6y ngu7o7i2 d9u7o7ng2", "tiếng đây người đường"),
    ("number", "na8m 2026 ", "năm 2026 "),
    ("english", "issue ", "issue "),
    ("telex keys", "vieejt ", "vieejt "),
]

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

// `--capitals`: the capital that starts a sentence is switched on for the
// run and its cases are typed. The stored choice is put back at the end.
enum Capitals {
    static let on = CommandLine.arguments.contains("--capitals")

    private static let key = "AutoCapitalizeAfterPunctuation" as CFString
    private static let domain = inputMethod as CFString
    private static var before: CFPropertyList?
    private static var touched = false

    static func begin() {
        guard on, !touched else { return }
        before = CFPreferencesCopyAppValue(key, domain)
        touched = true
        CFPreferencesSetAppValue(key, 1 as CFNumber, domain)
        CFPreferencesAppSynchronize(domain)
        usleep(700_000)
    }

    static func end() {
        guard touched else { return }
        CFPreferencesSetAppValue(key, before, domain)
        CFPreferencesAppSynchronize(domain)
        touched = false
    }
}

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

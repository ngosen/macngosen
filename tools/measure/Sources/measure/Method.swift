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

/// Sentences every mode types the same way: keys, then the text expected.
/// Digits put the marks; a number stays a number; Telex keys are letters.
let vniLines = [
    ("sentence", "xin cha2o ba5n", "xin chào bạn"),
    ("edits in a row", "tie61ng d9a6y ngu7o7i2 d9u7o7ng2", "tiếng đây người đường"),
    ("number", "na8m 2026 ", "năm 2026 "),
    ("english", "issue ", "issue "),
    ("telex keys", "vieejt ", "vieejt "),
]

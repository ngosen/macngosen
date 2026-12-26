import Foundation

// The user's list of applications to type in without marks, for the modes
// that measure it. `plain`: the application under test is listed for the
// whole run and what comes out must be what was typed. `switched`: it is
// listed and unlisted in the middle of a word.
enum Plain {
    static var mode = ""
    static var active: Bool { !mode.isEmpty }

    private static let key = "PlainApps" as CFString
    private static let domain = inputMethod as CFString
    private static var before: CFPropertyList?
    private static var touched = false
    private static var began = Date()

    static func entries() -> Int {
        (CFPreferencesCopyAppValue(key, domain) as? [String])?.count ?? 0
    }

    private static func write(_ list: CFPropertyList?) {
        if !touched {
            before = CFPreferencesCopyAppValue(key, domain)
            touched = true
            began = Date()
        }
        CFPreferencesSetAppValue(key, list, domain)
        CFPreferencesAppSynchronize(domain)
        // The input method learns of it from the preferences service.
        usleep(700_000)
    }

    static func begin(_ bundle: String) {
        guard active else { return }
        began = Date()
        mode == "plain" ? on(bundle) : off()
    }

    static func on(_ bundle: String) { write([bundle] as CFArray) }
    static func off() { write(nil) }

    /// Puts the list back as it was. In the two modes, also asks the log
    /// whether the input method was called and saw the list: text typed as
    /// it is proves nothing when no key reached it.
    static func end() -> Int32 {
        guard touched else { return 0 }
        CFPreferencesSetAppValue(key, before, domain)
        CFPreferencesAppSynchronize(domain)
        touched = false
        let format = DateFormatter()
        format.dateFormat = "yyyy-MM-dd HH:mm:ss"
        let show = Process()
        let pipe = Pipe()
        show.executableURL = URL(fileURLWithPath: "/usr/bin/log")
        show.arguments = [
            "show", "--start", format.string(from: began.addingTimeInterval(-1)), "--style", "compact", "--predicate",
            "subsystem == \"io.github.ngosen.inputmethod\" AND eventMessage BEGINSWITH \"plain: \"",
        ]
        show.standardOutput = pipe
        show.standardError = FileHandle.nullDevice
        guard (try? show.run()) != nil else {
            print("plain: the log cannot be read")
            return 1
        }
        let lines = String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
        show.waitUntilExit()
        let on = lines.components(separatedBy: "plain: on").count - 1
        let off = lines.components(separatedBy: "plain: off").count - 1
        let enough = on >= 1 && (mode == "plain" || off >= 1)
        print("plain: the input method turned marks off \(on) times, on again \(off) times\(enough ? "" : " — NOT ENOUGH, nothing is proved")")
        return enough ? 0 : 1
    }
}

// Checks that settings survive the way to the backup code and back, in a preferences domain of its
// own: tools/check.sh compiles this with app/Sources/NgoSen/StateText.swift.
import Foundation

let domain = "macngosen.state-check.\(ProcessInfo.processInfo.processIdentifier)"
let defaults = UserDefaults(suiteName: domain)!
defer { defaults.removePersistentDomain(forName: domain) }
var failed = 0

func check(_ name: String, _ passes: Bool) {
    print("\(passes ? "ok   " : "FAIL ") \(name)")
    if !passes { failed += 1 }
}

func stored() -> [String: Any] { defaults.persistentDomain(forName: domain) ?? [:] }

func store(_ state: String) {
    let values = StateText.read(state).values
    for name in StateText.gone(from: stored(), in: values) { defaults.removeObject(forKey: name) }
    for (name, value) in values { defaults.set(value, forKey: name) }
}

defaults.set("VNI", forKey: "InputMethod")
defaults.set(1, forKey: "ShortOnsets")
defaults.set(["vn\tViệt Nam", "a\\nb\tmột\\nhai"], forKey: "MacroTable")
defaults.set(["1\tstk\tmột\\nhai\\\\"], forKey: "MacroTemplates")
defaults.set(["com.apple.textedit\toff\t\t\tTextEdit"], forKey: "AppRules")
defaults.set(["đã mã hoá\\nxuống dòng"], forKey: "ListOfALaterVersion")
let first = stored()
let state = StateText.write(first, kept: "ko\n")

check("kept abbreviations come back", StateText.read(state).kept == "ko\n")
defaults.set("Telex", forKey: "InputMethod")
defaults.set(1, forKey: "ModernStyle")
defaults.removeObject(forKey: "MacroTable")
store(state)
check("everything stored comes back, and nothing else stays", NSDictionary(dictionary: stored()).isEqual(to: first))

// Neither can travel as lines.
defaults.set("một\thai", forKey: "WithTab")
defaults.set(Date(timeIntervalSince1970: 0), forKey: "SomeDate")
store(state)
check("a value that cannot travel is not taken away", stored()["WithTab"] != nil && stored()["SomeDate"] != nil)
defaults.set(["một\nhai", "ba"], forKey: "MacroTable")
check("an item with a line break is left out alone", StateText.write(stored(), kept: "").contains("l\tMacroTable\tba\n"))

store("")
check("an empty state clears the rest", Set(stored().keys) == ["WithTab", "SomeDate"])
defaults.removePersistentDomain(forName: domain)
exit(failed == 0 ? 0 : 1)

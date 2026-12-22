// Types into the fixture window and compares the real value of each field.

import AppKit
import Carbon

struct FieldCase {
    let name: String
    let field: String
    let steps: (Target, URL) throws -> Void
    let marks: String
    let abc: String
}

let fieldCases = [
    FieldCase(name: "plain sentence", field: "plain", steps: { target, _ in try target.line("xin chaof banj") }, marks: "xin chào bạn", abc: "xin chaof banj"),
    FieldCase(
        name: "plain backspace", field: "plain",
        steps: { target, _ in
            try target.line("vieet")
            try target.key(backspace)
            try target.key(backspace)
            try target.line("eejt")
        }, marks: "việt", abc: "vieeejt"),
    FieldCase(name: "plain english", field: "plain", steps: { target, _ in try target.line("issue ") }, marks: "issue ", abc: "issue "),
    // Nothing may change in a field that cannot be edited.
    FieldCase(name: "read-only", field: "readonly", steps: { target, _ in try target.line("as") }, marks: "chi doc", abc: "chi doc"),
    // A fake password. Last: a password bans rewriting for the session.
    FieldCase(name: "password", field: "secure", steps: { target, _ in try target.line("banj as") }, marks: "banj as", abc: "banj as"),
    // Shown after the first letters: still a password, still not rewritten.
    FieldCase(
        name: "password shown midway", field: "secure",
        steps: { target, folder in
            try target.line("ban")
            try "show".write(to: folder.appendingPathComponent("command"), atomically: true, encoding: .utf8)
            usleep(500_000)
            try target.line("j as")
        }, marks: "banj as", abc: "banj as"),
]

func fixtureState(_ folder: URL) -> [String: Any]? {
    guard let data = try? Data(contentsOf: folder.appendingPathComponent("state")),
        let state = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
        let at = state["at"] as? Double, Date().timeIntervalSince1970 - at < 0.5
    else { return nil }
    return state
}

func runField(marks: Bool) -> Int32 {
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    let before = currentSource()
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("measure-\(UUID().uuidString)")
    let mark = "mn" + UUID().uuidString.prefix(8).lowercased()
    let fixture = Process()
    var status: Int32 = 0
    do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        try select(marks ? inputMethod : "com.apple.keylayout.ABC")
        let wanted = currentSource()
        fixture.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
        fixture.arguments = ["fixture", folder.path, mark]
        try fixture.run()

        var wantedField = ""
        let target = Target(owner: .process(fixture.processIdentifier), mark: mark) {
            // The fixture says itself which field has the caret.
            guard let state = fixtureState(folder) else { throw Failure("the fixture stopped reporting") }
            guard state["key"] as? Bool == true, state["focus"] as? String == wantedField else {
                throw Failure("the caret is not in the field under test")
            }
        }
        for test in fieldCases {
            wantedField = test.field
            try "reset \(test.field)".write(to: folder.appendingPathComponent("command"), atomically: true, encoding: .utf8)
            var ready = false
            for _ in 0..<50 where !ready {
                usleep(100_000)
                ready = (try? target.check()) != nil && fixtureState(folder)?["plain"] as? String == ""
            }
            guard ready else { throw Failure("the fixture window did not take focus for \(test.name)") }
            // macOS itself switches to a Latin keyboard inside a password field.
            guard test.field == "secure" || currentSource() == wanted else { throw Failure("input source changed to \(currentSource())") }
            usleep(300_000)
            try test.steps(target, folder)
            // Late edits settle within 200 ms.
            usleep(600_000)
            let got = fixtureState(folder)?[test.field] as? String
            let want = marks ? test.marks : test.abc
            if got == want {
                print("field \(test.name): ok [\(want)]")
            } else {
                print("field \(test.name): WRONG got [\(got ?? "no value")] want [\(want)]")
                status = 1
            }
        }
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    if fixture.isRunning { fixture.terminate() }
    if let previous = source(before) { TISSelectInputSource(previous) }
    try? FileManager.default.removeItem(at: folder)
    return status
}

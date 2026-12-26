// Types into a document of this tool's own, opened in a real application,
// and reads the result from the file the application saves.

import AppKit
import Carbon

struct DocumentCase {
    let name: String
    let steps: (Target) throws -> Void
    let marks: String
    let abc: String
}

let documentCases = [
    DocumentCase(name: "sentence", steps: { try $0.line("xin chaof banj") }, marks: "xin chào bạn", abc: "xin chaof banj"),
    DocumentCase(
        name: "backspace",
        steps: {
            try $0.line("vieet")
            try $0.key(backspace)
            try $0.key(backspace)
            try $0.line("eejt")
        }, marks: "việt", abc: "vieeejt"),
    DocumentCase(
        name: "mark after the space",
        steps: {
            try $0.line("vieet ")
            try $0.key(backspace)
            try $0.line("j ")
        }, marks: "việt ", abc: "vieetj "),
    DocumentCase(name: "english", steps: { try $0.line("issue ") }, marks: "issue ", abc: "issue "),
    // Words that take several edits in a row.
    DocumentCase(
        name: "edits in a row", steps: { try $0.line("tieengs ddaay nguwowif dduwowngf") }, marks: "tiếng đây người đường",
        abc: "tieengs ddaay nguwowif dduwowngf"),
]

/// The text of the saved document, without the line end an application adds.
func saved(_ file: URL) -> String? {
    var text: String?
    if file.pathExtension == "docx" {
        let convert = Process()
        let pipe = Pipe()
        convert.executableURL = URL(fileURLWithPath: "/usr/bin/textutil")
        convert.arguments = ["-convert", "txt", "-stdout", file.path]
        convert.standardOutput = pipe
        convert.standardError = FileHandle.nullDevice
        guard (try? convert.run()) != nil else { return nil }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        convert.waitUntilExit()
        text = String(data: data, encoding: .utf8)
    } else {
        text = try? String(contentsOf: file, encoding: .utf8)
    }
    while text?.last?.isNewline == true { text?.removeLast() }
    return text
}

func modified(_ file: URL) -> Date? {
    (try? FileManager.default.attributesOfItem(atPath: file.path))?[.modificationDate] as? Date
}

// Listed and unlisted in the middle of a word. Where the text can be read
// back the word may still get its marks; what must not come out is a word
// edited from what was remembered before the letter typed unseen.
private func switchedCase(_ bundle: String) -> DocumentCase {
    DocumentCase(
        name: "listed in mid-word",
        steps: {
            try $0.line("vie")
            Plain.on(bundle)
            try $0.line("e")
            Plain.off()
            try $0.line("jt")
        }, marks: "việt", abc: "vieejt")
}

/// Opens the note in Obsidian with a profile and a vault made for this run:
/// the notes and settings of the user are neither read nor written.
private func openVault(_ folder: URL, note: String) throws {
    let profile = folder.appendingPathComponent("profile")
    let vault = folder.appendingPathComponent("vault")
    try FileManager.default.createDirectory(at: profile, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: vault.appendingPathComponent(".obsidian"), withIntermediateDirectories: true)
    func write(_ value: Any, _ file: URL) throws { try JSONSerialization.data(withJSONObject: value).write(to: file) }
    try write(
        ["vaults": ["0123456789abcdef": ["path": vault.path, "ts": 1, "open": true] as [String: Any]], "updateDisabled": true] as [String: Any],
        profile.appendingPathComponent("obsidian.json"))
    let leaf: [String: Any] = [
        "id": "leaf", "type": "leaf",
        "state": ["type": "markdown", "state": ["file": note, "mode": "source", "source": false] as [String: Any]] as [String: Any],
    ]
    let tabs: [String: Any] = ["id": "tabs", "type": "tabs", "children": [leaf]]
    try write(
        ["main": ["id": "main", "type": "split", "children": [tabs], "direction": "vertical"] as [String: Any], "active": "leaf"] as [String: Any],
        vault.appendingPathComponent(".obsidian/workspace.json"))
    try run("/usr/bin/open", ["-n", "-b", "md.obsidian", "--args", "--user-data-dir=\(profile.path)"])
}

func runDocument(bundle: String, marks: Bool) -> Int32 {
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    let before = currentSource()
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("measure-\(UUID().uuidString)")
    let mark = "mn" + UUID().uuidString.prefix(8).lowercased()
    let word = bundle == "com.microsoft.Word"
    let vault = bundle == "md.obsidian"
    let file = folder.appendingPathComponent(vault ? "vault/\(mark).md" : mark + (word ? ".docx" : ".txt"))
    let target = Target(owner: .bundle(bundle), mark: mark)
    var status: Int32 = 0
    let tidy = Tidy(bundle: bundle)
    var opened = false
    do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        if word {
            let empty = folder.appendingPathComponent("empty.txt")
            try "".write(to: empty, atomically: true, encoding: .utf8)
            try run("/usr/bin/textutil", ["-convert", "docx", "-output", file.path, empty.path])
        } else {
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try "".write(to: file, atomically: true, encoding: .utf8)
        }
        try select(marks || Plain.active ? inputMethod : "com.apple.keylayout.ABC")
        let wanted = currentSource()
        Plain.begin(bundle)
        Method.begin()
        allSwitched.forEach { $0.begin() }
        if vault {
            // A second copy would share the bundle identifier with the user's own window.
            guard NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty else {
                throw Failure("Obsidian is running; quit it first")
            }
            try openVault(folder, note: file.lastPathComponent)
        } else {
            try run("/usr/bin/open", ["-b", bundle, file.path])
        }
        opened = true
        var ready = false
        for _ in 0..<200 where !ready {
            usleep(200_000)
            ready = (try? target.check()) != nil
        }
        guard ready else { throw Failure("the document did not open in front, or a dialog is in the way") }
        usleep(1_500_000)
        let vniCases = vniLines.map { line in DocumentCase(name: "vni \(line.0)", steps: { try $0.line(line.1) }, marks: line.2, abc: line.1) }
        let optionCases = optionLines()?.map { line in DocumentCase(name: line.0, steps: { try $0.option(line.1) }, marks: line.2, abc: line.1) }
        // Switched off in the application: the key is the application's and nothing switches.
        let offCase = DocumentCase(
            name: "language key where switched off",
            steps: {
                Plain.on(bundle)
                try $0.language("vieejt ~")
                Plain.off()
                try $0.line(" vieejt")
            // VS Code wraps lines with it.
            }, marks: bundle == "com.microsoft.VSCode" ? "vieejt  việt" : "vieejt Ω việt", abc: "vieejt Ω vieejt")
        let extra = Language.on && !languageTap ? [offCase] : []
        for test in Plain.mode == "switched" ? [switchedCase(bundle)] : optionCases.map({ $0 + extra }) ?? (Method.vni ? vniCases : documentCases) {
            guard currentSource() == wanted else { throw Failure("input source changed to \(currentSource())") }
            // Empty the document: select all, erase. Both go only to the
            // window carrying this run's mark.
            try target.key(0, command: true)
            try target.key(backspace)
            usleep(300_000)
            try test.steps(target)
            usleep(700_000)
            let stamp = modified(file)
            try target.key(1, command: true)
            for _ in 0..<30 where modified(file) == stamp { usleep(100_000) }
            usleep(300_000)
            // Saving may put a dialog up; nothing more is typed if so.
            try target.check()
            let got = saved(file)
            let want = marks ? test.marks : test.abc
            if got == want || (Plain.mode == "switched" && got == test.marks) {
                print("document \(test.name): ok [\(got ?? "")]")
            } else {
                print("document \(test.name): WRONG got [\(got ?? "unreadable")] want [\(want)]")
                status = 1
            }
        }
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    // Close only a window that is provably this run's and in front.
    if opened, (try? target.check()) != nil {
        try? press(13, command: true)
        usleep(800_000)
    }
    tidy.finish()
    status = max(status, Plain.end())
    if let previous = source(before) { TISSelectInputSource(previous) }
    try? FileManager.default.removeItem(at: folder)
    return status
}

import AppKit
import ApplicationServices
import Carbon
import Foundation

// `measure terminal com.microsoft.VSCode <mode>`: the terminal inside
// VS Code. The editor cannot be told to open a terminal of this run's own
// from outside, so the run uses the window that is open: it opens a new
// terminal with the editor's shortcut, types only while that terminal's
// box has the focus and its shell is alive, and ends that shell.

private func zshes() -> Set<String> {
    let list = Process()
    let pipe = Pipe()
    list.executableURL = URL(fileURLWithPath: "/bin/ps")
    list.arguments = ["-axo", "pid=,ppid=,comm="]
    list.standardOutput = pipe
    guard (try? list.run()) != nil else { return [] }
    let text = String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
    list.waitUntilExit()
    // "pid ppid": a new terminal's shell starts helpers that are shells too.
    return Set(
        text.split(separator: "\n").filter { $0.hasSuffix("/zsh") }.map {
            let words = $0.split(separator: " ")
            return "\(words[0]) \(words[1])"
        })
}

private func terminalHasFocus(_ pid: pid_t) -> Bool {
    guard let element = attribute(AXUIElementCreateApplication(pid), kAXFocusedUIElementAttribute), CFGetTypeID(element) == AXUIElementGetTypeID()
    else { return false }
    return (attribute(element as! AXUIElement, "AXDOMClassList") as? [String] ?? []).contains("xterm-helper-textarea")
}

private func control(_ code: CGKeyCode, shift: Bool = false) throws {
    guard let down = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true),
        let up = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false)
    else { throw Failure("a key event could not be made") }
    let flags: CGEventFlags = shift ? [.maskControl, .maskShift] : .maskControl
    down.flags = flags
    up.flags = flags
    modifier(59, .maskControl, down: true)
    defer { modifier(59, .maskControl, down: false) }
    down.post(tap: .cghidEventTap)
    usleep(40_000)
    up.post(tap: .cghidEventTap)
    usleep(keyGap)
}

func runCodeTerminal(bundle: String, mode: String) -> Int32 {
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    guard let editor = NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first else {
        print("STOP: \(bundle) is not running; open it with a window first")
        return 3
    }
    let pid = editor.processIdentifier
    let before = currentSource()
    // Digits only: the path is typed through the input method.
    let folder = URL(fileURLWithPath: "/tmp/\(UInt32.random(in: 10_000_000...99_999_999))")
    var status: Int32 = 0
    var shell: pid_t = 0
    var own = ""
    // Every terminal shell that appeared at this run's shortcut. Measured:
    // with the panel closed the editor opens two.
    var opened: [String] = []
    let target = Target(owner: .bundle(bundle), mark: "") {
        guard terminalHasFocus(pid) else { throw Failure("the terminal box lost the focus") }
        guard zshes().contains(own) else { throw Failure("the shell of this run has ended") }
    }
    do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        for (name, source) in prompts {
            let path = folder.appendingPathComponent(name).path
            try source.write(toFile: path, atomically: true, encoding: .utf8)
            try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: path)
        }
        // Chosen before the editor comes to the front, and kept: measured,
        // a keyboard chosen from outside once the terminal has the focus
        // does not always reach the input method.
        try select(mode == "abc" ? "com.apple.keylayout.ABC" : inputMethod)
        let wanted = currentSource()
        Plain.begin(bundle)
        Language.begin()
        editor.activate(options: [])
        sleep(2)
        guard focusedApplication()?.pid == pid else { throw Failure("the editor did not come to the front") }
        let shells = zshes()
        // The editor's shortcut for a new terminal.
        try control(50, shift: true)
        sleep(4)
        let fresh = zshes().subtracting(shells)
        let ids = Set(fresh.map { String($0.split(separator: " ")[0]) })
        let new = fresh.filter {
            let parent = String($0.split(separator: " ")[1])
            return parent != "1" && !ids.contains(parent)
        }
        opened = Array(new)
        guard !new.isEmpty, terminalHasFocus(pid) else { throw Failure("no new terminal of this run has the focus (\(new.count) new shells)") }
        guard currentSource() == wanted else { throw Failure("input source changed to \(currentSource())") }
        // The shell with the focus names itself; until then the proof is
        // the terminal box in focus right after the shortcut.
        let unnamed = Target(owner: .bundle(bundle), mark: "") {
            guard terminalHasFocus(pid) else { throw Failure("the terminal box lost the focus") }
        }
        try unnamed.line("cd \(folder.path)")
        try unnamed.key(enter)
        try unnamed.line("echo $$ > 0")
        try unnamed.key(enter)
        usleep(800_000)
        let named = (try? String(contentsOfFile: folder.appendingPathComponent("0").path, encoding: .utf8)).flatMap {
            pid_t($0.trimmingCharacters(in: .whitespacesAndNewlines))
        }
        guard let named, let line = new.first(where: { $0.hasPrefix("\(named) ") }) else {
            throw Failure("the terminal in focus is not one this run opened")
        }
        own = line
        shell = named

        let listed = Case(
            name: "9",
            steps: {
                try $0.line("echo vie")
                Plain.on(bundle)
                try $0.line("e")
                Plain.off()
                try $0.line("jt > 9")
                try $0.key(enter)
            }, marks: "vieejt", passive: "vieejt")
        // A key of the line's own right after a word: a word still being composed must reach the
        // line before it.
        let after = [
            Case(name: "10", steps: { try $0.line("> 10 echo xin chaof"); try $0.key(enter) }, marks: "xin chào", passive: "xin chaof"),
            Case(
                name: "11",
                steps: {
                    try $0.line("echo > 98765")
                    try $0.key(enter)
                    try $0.line("echo 987")
                    try $0.key(48)
                    usleep(600_000)
                    try $0.line(" > 11")
                    try $0.key(enter)
                }, marks: "98765", passive: "98765"),
        ]
        let languageCases = zip(["la", "lb", "lc", "ld"], languageLines).map { file, line in
            Case(name: file, steps: { try $0.language("echo \(line.1) > \(file)"); try $0.key(enter) }, marks: line.2, passive: "")
        }
        for test in Plain.mode == "switched" ? [listed] : Language.on ? languageCases : cases.filter({ !$0.known && $0.name != reopened.name }) + after {
            try test.steps(target)
            usleep(700_000)
            let path = folder.appendingPathComponent(test.name).path
            let got = (try? String(contentsOfFile: path, encoding: .utf8))?.trimmingCharacters(in: .newlines)
            let want = mode == "marks" ? test.marks : test.passive
            // The strings are this tool's own test words, never a user's text.
            if got == want {
                print("case \(test.name): ok [\(want)]")
            } else {
                print("case \(test.name): WRONG got [\(got ?? "no file")] want [\(want)]")
                status = 1
            }
        }
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    // End the shell of this run: at its prompt if the terminal still has
    // the focus, by its process number otherwise.
    if shell > 1, (try? target.check()) != nil {
        try? control(8)
        usleep(400_000)
        try? control(2)
        sleep(1)
    }
    for line in opened where zshes().contains(line) {
        if let id = pid_t(line.split(separator: " ")[0]) { kill(id, SIGHUP) }
    }
    usleep(500_000)
    let left = opened.filter { zshes().contains($0) }.count
    if left > 0 { print("NOTE: \(left) terminals this run opened are still there") }
    release()
    status = max(status, Plain.end())
    if let previous = source(before) { TISSelectInputSource(previous) }
    try? FileManager.default.removeItem(at: folder)
    return status
}

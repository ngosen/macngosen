// Drives a terminal through the input method and compares what the shell
// received with what was expected. Types only its own test strings, into a
// window it opened and can recognise.

import AppKit
import ApplicationServices
import Carbon

let inputMethod = "io.github.ngosen.inputmethod.NgoSenDev"

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

// MARK: Input sources

func source(_ id: String) -> TISInputSource? {
    let filter = [kTISPropertyInputSourceID as String: id] as CFDictionary
    return (TISCreateInputSourceList(filter, false)?.takeRetainedValue() as? [TISInputSource])?.first
}

func currentSource() -> String {
    // The answer is a copy kept current by the run loop, which this tool
    // otherwise never runs: unspun, it kept reporting a source that another
    // window had already replaced.
    RunLoop.current.run(until: Date().addingTimeInterval(0.02))
    let current = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
    guard let raw = TISGetInputSourceProperty(current, kTISPropertyInputSourceID) else { return "" }
    return Unmanaged<CFString>.fromOpaque(raw).takeUnretainedValue() as String
}

func select(_ id: String) throws {
    guard let wanted = source(id) else { throw Failure("input source \(id) is not installed or not enabled") }
    guard TISSelectInputSource(wanted) == noErr else { throw Failure("input source \(id) could not be selected") }
    // The selection is asked back, not assumed.
    for _ in 0..<20 where currentSource() != id { usleep(100_000) }
    guard currentSource() == id else { throw Failure("input source is \(currentSource()), not \(id)") }
}

// MARK: Keys

// Key codes of the US layout. Characters are sent as key codes: a character
// handed to the system as text skips the input method for some of them.
let plain: [Character: CGKeyCode] = [
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13,
    "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "=": 24, "9": 25,
    "7": 26, "-": 27, "8": 28, "0": 29, "]": 30, "o": 31, "u": 32, "[": 33, "i": 34, "p": 35, "l": 37, "j": 38,
    "'": 39, "k": 40, ";": 41, "\\": 42, ",": 43, "/": 44, "n": 45, "m": 46, ".": 47, " ": 49, "`": 50,
]
let shifted: [Character: CGKeyCode] = [">": 47, "<": 43, "$": 21, "_": 27, "?": 44, ":": 41, "\"": 39, "!": 18, "|": 42]
let enter: CGKeyCode = 36
let backspace: CGKeyCode = 51

var keyGap: useconds_t = 60_000
/// Fast typists press the next key before letting go of the last one.
var overlap = false
/// A line's keys about 3 ms apart: some arrive while the word before them is still being replaced.
let burst = CommandLine.arguments.contains("--burst")
var heldUp: CGEvent?

/// Lets go of a key still held in overlapping mode.
func release() {
    heldUp?.post(tap: .cghidEventTap)
    heldUp = nil
}

/// Presses or releases a modifier key itself: a shortcut typed by hand announces it first.
func modifier(_ code: CGKeyCode, _ flag: CGEventFlags, down: Bool) {
    guard let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down) else { return }
    event.type = .flagsChanged
    event.flags = down ? flag : []
    event.post(tap: .cghidEventTap)
    usleep(20_000)
}

func press(_ code: CGKeyCode, shift: Bool = false, command: Bool = false) throws {
    guard let down = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true),
        let up = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false)
    else { throw Failure("a key event could not be made") }
    // Set outright, so a modifier held by an earlier event does not leak in.
    let flags: CGEventFlags = shift ? .maskShift : command ? .maskCommand : []
    down.flags = flags
    up.flags = flags
    if command { modifier(55, .maskCommand, down: true) }
    defer { if command { modifier(55, .maskCommand, down: false) } }
    down.post(tap: .cghidEventTap)
    usleep(burst ? 1_000 : 8_000)
    if overlap && !command {
        // The key before goes up only now, after this one went down.
        release()
        heldUp = up
    } else {
        release()
        up.post(tap: .cghidEventTap)
    }
    usleep(keyGap)
}

// MARK: The window under test

/// The application owning the frontmost ordinary window, read from the window
/// server each time. NSWorkspace answers from a copy that only a running
/// event loop keeps current, which this tool does not have: it went on
/// typing into another application.
func focusedApplication() -> (pid: pid_t, bundle: String)? {
    let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
    guard let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else { return nil }
    // Front to back; layer 0 leaves out the menu bar, the Dock and overlays.
    guard let front = windows.first(where: { $0[kCGWindowLayer as String] as? Int == 0 }),
        let pid = front[kCGWindowOwnerPID as String] as? pid_t
    else { return nil }
    return (pid, NSRunningApplication(processIdentifier: pid)?.bundleIdentifier ?? "")
}

func focusedTitle(of pid: pid_t) -> String {
    var window: CFTypeRef?
    guard AXUIElementCopyAttributeValue(AXUIElementCreateApplication(pid), kAXFocusedWindowAttribute as CFString, &window) == .success,
        let window, CFGetTypeID(window) == AXUIElementGetTypeID()
    else { return "" }
    var title: CFTypeRef?
    AXUIElementCopyAttributeValue(window as! AXUIElement, kAXTitleAttribute as CFString, &title)
    return title as? String ?? ""
}

func run(_ tool: String, _ arguments: [String]) throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: tool)
    process.arguments = arguments
    process.standardOutput = FileHandle.nullDevice
    try process.run()
    process.waitUntilExit()
    guard process.terminationStatus == 0 else { throw Failure("\(tool) failed") }
}

enum Owner {
    case bundle(String)
    case process(pid_t)
    /// A system panel that floats above the windows: the search field of
    /// this process must hold the keyboard.
    case panel(pid_t)
}

struct Target {
    let owner: Owner
    let mark: String
    /// A further proof that the right field has focus, where one exists.
    var also: () throws -> Void = {}

    /// Keys go nowhere unless the window in front is the one opened here.
    func check() throws {
        if case .panel(let pid) = owner {
            guard searchField(of: pid) != nil else { throw Failure("the search panel does not hold the keyboard") }
            return
        }
        guard let front = focusedApplication() else { throw Failure("the application with focus cannot be told") }
        switch owner {
        case .bundle(let bundle):
            guard front.bundle == bundle else { throw Failure("\(front.bundle) has focus, not the application under test") }
        case .process(let pid):
            guard front.pid == pid else { throw Failure("another application has focus, not the fixture") }
        case .panel:
            return
        }
        // No mark: a window this run did not open, proved by `also` alone.
        guard mark.isEmpty || focusedTitle(of: front.pid).contains(mark) else {
            throw Failure("the focused window is not the one opened for this run")
        }
        try also()
    }

    /// Checked before every key: a window that takes focus in the middle
    /// of a line must not receive the rest of it.
    func line(_ text: String) throws {
        // The check alone takes longer than the gap; a whole line takes less than one slow key.
        if burst { try check() }
        let gap = keyGap
        if burst { keyGap = 2_000 }
        defer {
            keyGap = gap
            if burst { usleep(300_000) }
        }
        for character in text {
            if !burst { try check() }
            if let code = plain[character] {
                try press(code)
            } else if let code = shifted[character] {
                try press(code, shift: true)
            } else {
                throw Failure("no key for \(character)")
            }
        }
        // No key stays down across a pause.
        release()
    }

    func key(_ code: CGKeyCode, command: Bool = false) throws {
        try check()
        try press(code, command: command)
    }
}

// MARK: Cases

struct Case {
    let name: String
    let steps: (Target) throws -> Void
    let marks: String
    let passive: String
    /// Reported, not judged: a limit already known, measured to keep it in view.
    var known = false
}

/// Programs that ask for a fake password the way real ones do. Short names
/// without letters Telex would change.
let prompts = [
    // Echo off, line mode: what sudo and ssh do on this machine.
    "p1": """
        #!/usr/bin/python3
        import sys, termios
        old = termios.tcgetattr(0)
        new = termios.tcgetattr(0)
        new[3] = (new[3] & ~termios.ECHO) | termios.ICANON
        termios.tcsetattr(0, termios.TCSAFLUSH, new)
        print("Password: ", end="", flush=True)
        try:
            line = sys.stdin.readline().rstrip("\\n")
        finally:
            termios.tcsetattr(0, termios.TCSAFLUSH, old)
        open(sys.argv[1], "w").write(line + "\\n")
        """,
    // Raw mode, a star per key: a prompt drawn by the program itself.
    "p2": """
        #!/usr/bin/python3
        import os, sys, termios, tty
        old = termios.tcgetattr(0)
        tty.setraw(0)
        os.write(1, b"Password: ")
        got = b""
        try:
            while True:
                c = os.read(0, 1)
                if c in (b"\\r", b"\\n"):
                    break
                got += c
                os.write(1, b"*")
        finally:
            termios.tcsetattr(0, termios.TCSAFLUSH, old)
        open(sys.argv[1], "wb").write(got + b"\\n")
        """,
    // The prompt of another machine: p1 behind a terminal of its own, as
    // over ssh. The outer terminal only relays and shows nothing hidden.
    "p3": """
        #!/usr/bin/python3
        import os, pty, select, sys, termios, tty
        inner = os.path.join(os.path.dirname(os.path.abspath(sys.argv[0])), "p1")
        pid, master = pty.fork()
        if pid == 0:
            os.execv(inner, [inner, sys.argv[1]])
        old = termios.tcgetattr(0)
        tty.setraw(0)
        try:
            while True:
                ready, _, _ = select.select([0, master], [], [])
                if 0 in ready:
                    os.write(master, os.read(0, 1024))
                if master in ready:
                    try:
                        data = os.read(master, 1024)
                    except OSError:
                        break
                    if not data:
                        break
                    os.write(1, data)
        finally:
            termios.tcsetattr(0, termios.TCSAFLUSH, old)
        """,
]

func ask(_ program: String, into file: String) -> (Target) throws -> Void {
    {
        try $0.line("./\(program) \(file)")
        try $0.key(enter)
        usleep(900_000)
        // Control for the clean-up: a stop while a prompt is waiting.
        if CommandLine.arguments.contains("--stop-in-prompt") { throw Failure("stopped inside a prompt, as asked") }
        try $0.line("banj as")
        try $0.key(enter)
        usleep(600_000)
    }
}

/// The mark forgotten before the Space, typed after Backspace.
let reopened = Case(
    name: "reopened",
    steps: {
        try $0.line("echo vieet ")
        try $0.key(backspace)
        try $0.line("j > reopened")
        try $0.key(enter)
    }, marks: "việt", passive: "vieetj")

let cases = [
    Case(name: "1", steps: { try $0.line("echo xin chaof banj > 1"); try $0.key(enter) }, marks: "xin chào bạn", passive: "xin chaof banj"),
    Case(
        name: "2",
        steps: {
            try $0.line("echo vieet")
            try $0.key(backspace)
            try $0.key(backspace)
            try $0.line("eejt > 2")
            try $0.key(enter)
        }, marks: "việt", passive: "vieeejt"),
    // A fake password at a prompt that hides input: never rewritten.
    Case(
        name: "3",
        steps: {
            try $0.line("read -s x")
            try $0.key(enter)
            usleep(600_000)
            try $0.line("banj as")
            try $0.key(enter)
            usleep(600_000)
            try $0.line("echo $x > 3")
            try $0.key(enter)
        }, marks: "banj as", passive: "banj as"),
    // After a prompt the line is a command line again.
    Case(name: "4", steps: { try $0.line("echo vieejt > 4"); try $0.key(enter) }, marks: "việt", passive: "vieejt"),
    Case(name: "5", steps: ask("p1", into: "5"), marks: "banj as", passive: "banj as"),
    Case(name: "6", steps: { try $0.line("echo vieejt > 6"); try $0.key(enter) }, marks: "việt", passive: "vieejt"),
    Case(name: "7", steps: ask("p2", into: "7"), marks: "banj as", passive: "banj as", known: true),
    Case(name: "8", steps: ask("p3", into: "8"), marks: "banj as", passive: "banj as", known: true),
    reopened,
]

// MARK: Run

func usage() -> Never {
    print(
        """
        usage: measure terminal <bundle id> marks|passive|abc|plain|switched
               measure field marks|abc
               measure web <bundle id> marks|abc|shown-first|plain|switched
               measure document <bundle id> marks|abc|plain|switched
               measure docs <bundle id> <address> marks|abc|plain|switched
               measure search marks|abc [--spotlight]
               measure omnibox <bundle id> marks|abc
               measure focus <seconds>
        options: --gap-ms N          pause after each key (default 60)
                 --overlap           press each key before releasing the one before
                 --burst             type each line with about 3 ms between keys
                 --allow-other-tools run although another typing tool is running
                 --composed with omnibox: the browser is composed as marked text (no Accessibility
                            permission for the input method), so no word meets a suggestion
                 --own-profile       with web: a Chromium browser starts with a profile of the run's own
                 --capitals          with marks in web and document: the capital that
                                     starts a sentence is on and its cases are typed
                 --pairs             the same for two spaces and two hyphens
                 --chat              the same for chat abbreviations, Backspace included
                 --guess             the same for fixing mistyped words and guessing
                                     marks, with learning off for the run
                 --macros            the same for abbreviations, with a table of the
                                     run's own (the stored one is put back)
                 --language          the same for the key that switches between Vietnamese
                                     and English; also docs and VS Code's terminal
                 --language-tap      the same with Option and Shift tapped together
                 --vni               with marks in terminal, web and document: the
                                     input method types VNI and VNI cases are typed
        modes: marks: the input method, marks expected; passive: the input
               method, no marks expected; abc: the plain keyboard; plain:
               the input method with the application on the list of those
               typed in without marks; switched: listed and unlisted in
               the middle of a word
        """)
    exit(64)
}

let arguments = CommandLine.arguments
// `measure focus <seconds>` prints which application has focus, typing nothing.
if arguments.count == 3, arguments[1] == "focus", let seconds = Double(arguments[2]) {
    var last = ""
    let end = Date().addingTimeInterval(seconds)
    while Date() < end {
        let now = focusedApplication()?.bundle ?? "unknown"
        if now != last { print(now); fflush(stdout); last = now }
        usleep(100_000)
    }
    exit(0)
}
if let at = arguments.firstIndex(of: "--gap-ms"), at + 1 < arguments.count, let gap = UInt32(arguments[at + 1]) {
    keyGap = gap * 1000
}
overlap = arguments.contains("--overlap")
atexit {
    release()
    Method.end()
    allSwitched.forEach { $0.end() }
}
if arguments.count == 4, arguments[1] == "fixture" { runFixture(folder: arguments[2], mark: arguments[3]) }
if arguments.count >= 3, arguments[1] == "field", ["marks", "abc"].contains(arguments[2]) {
    exit(runField(marks: arguments[2] == "marks"))
}
if arguments.count >= 3, arguments[1] == "search", ["marks", "abc"].contains(arguments[2]) {
    exit(runSearch(marks: arguments[2] == "marks"))
}
if arguments.count >= 4, arguments[1] == "omnibox", ["marks", "abc"].contains(arguments[3]) {
    exit(runOmnibox(bundle: arguments[2], marks: arguments[3] == "marks"))
}
// The two modes that measure the list of applications typed in without marks.
if let at = arguments.firstIndex(where: { ["plain", "switched"].contains($0) }), [3, 4].contains(at) { Plain.mode = arguments[at] }
if arguments.count >= 4, arguments[1] == "document", ["marks", "abc", "plain", "switched"].contains(arguments[3]) {
    exit(runDocument(bundle: arguments[2], marks: arguments[3] == "marks"))
}
if arguments.count >= 5, arguments[1] == "docs", ["marks", "abc", "plain", "switched"].contains(arguments[4]) {
    exit(runDocs(bundle: arguments[2], url: arguments[3], marks: arguments[4] == "marks"))
}
if arguments.count >= 5, arguments[1] == "sheet", ["marks", "abc"].contains(arguments[4]) {
    exit(runSheet(bundle: arguments[2], url: arguments[3], marks: arguments[4] == "marks"))
}
if arguments.count >= 4, arguments[1] == "web", ["marks", "abc", "shown-first", "plain", "switched"].contains(arguments[3]) {
    exit(runWeb(bundle: arguments[2], mode: arguments[3]))
}
guard arguments.count >= 4, arguments[1] == "terminal", ["marks", "passive", "abc", "plain", "switched"].contains(arguments[3]) else { usage() }
// The terminal inside an editor is not a window this tool can open.
if ["com.microsoft.VSCode", "com.microsoft.VSCodeInsiders", "com.vscodium"].contains(arguments[2]) {
    if let at = arguments.firstIndex(of: "--gap-ms"), at + 1 < arguments.count, let gap = UInt32(arguments[at + 1]) { keyGap = gap * 1000 }
    exit(runCodeTerminal(bundle: arguments[2], mode: arguments[3]))
}
let bundle = arguments[2]
let expectMarks = arguments[3] == "marks"
if let at = arguments.firstIndex(of: "--gap-ms"), at + 1 < arguments.count, let gap = UInt32(arguments[at + 1]) {
    keyGap = gap * 1000
}

if let stop = preflight(allowOtherTools: arguments.contains("--allow-other-tools")) { exit(stop) }

let before = currentSource()
let folder = FileManager.default.temporaryDirectory.appendingPathComponent("measure-\(UUID().uuidString)")
let mark = "mn" + UUID().uuidString.prefix(8).lowercased()

let tidy = Tidy(bundle: bundle)
var homedStarted = false

func restore() {
    if let previous = source(before) { TISSelectInputSource(previous) }
    // Last, once the shell and the window of this run are gone.
    defer {
        tidy.finish()
        if homedStarted { quitHomed(bundle) }
    }
    // After a stop the shell of this run is still waiting: end it, by the
    // process number it wrote down itself.
    let ready = folder.appendingPathComponent("ready").path
    if let shell = (try? String(contentsOfFile: ready, encoding: .utf8)).flatMap({ pid_t($0.trimmingCharacters(in: .whitespacesAndNewlines)) }), shell > 1 {
        // A terminal whose shell ends while a prompt is waiting turns
        // Secure Input on and keeps it, with nothing left to give it
        // back. Interrupt the prompt first, as Control-C would, and let
        // the terminal see the line return to normal.
        let list = Process()
        let pipe = Pipe()
        list.executableURL = URL(fileURLWithPath: "/usr/bin/pgrep")
        list.arguments = ["-P", String(shell)]
        list.standardOutput = pipe
        if (try? list.run()) != nil {
            let children = String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            list.waitUntilExit()
            for child in children.split(separator: "\n").compactMap({ pid_t($0) }) { kill(child, SIGINT) }
        }
        kill(shell, SIGINT)
        usleep(500_000)
        for _ in 0..<30 where IsSecureEventInputEnabled() { usleep(100_000) }
        kill(shell, SIGHUP)
    }
    if bundle == "com.apple.Terminal" {
        // Terminal keeps the window of a shell that has ended.
        usleep(500_000)
        // One window at a time: a filter over all windows fails as soon as
        // one of them has no name.
        let script = """
            tell application id "\(bundle)"
                repeat with w in (get every window)
                    try
                        if name of w contains "\(mark)" then close w saving no
                    end try
                end repeat
            end tell
            """
        try? run("/usr/bin/osascript", ["-e", script])
    }
    try? FileManager.default.removeItem(at: folder)
    if IsSecureEventInputEnabled() {
        print("WARNING: Secure Input is still on after the clean-up; the application holding it has to be quit")
    }
}
for number in [SIGINT, SIGTERM, SIGHUP] {
    signal(number) { _ in
        restore()
        exit(130)
    }
}

var status: Int32 = 0
do {
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    let script = folder.appendingPathComponent("session.command")
    // A bare shell: no prompt theme, no completion, nothing of the user's.
    let body = "#!/bin/zsh -f\ncd '\(folder.path)'\nprintf '\\033]0;\(mark)\\007'\necho $$ > ready\nexec /bin/zsh -f\n"
    try body.write(to: script, atomically: true, encoding: .utf8)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: script.path)
    for (name, source) in prompts {
        let path = folder.appendingPathComponent(name).path
        try source.write(toFile: path, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: path)
    }

    // The input source is chosen before the window exists: chosen after it
    // has focus, some runs never reach the input method.
    try select(arguments[3] == "abc" ? "com.apple.keylayout.ABC" : inputMethod)
    let wantedSource = currentSource()
    Plain.begin(bundle)
    Method.begin()
    Macros.begin()
    Language.begin()

    if bundle == "com.googlecode.iterm2" {
        // iTerm2 asks before running a .command file; its own scripting does not.
        try run("/usr/bin/osascript", ["-e", "tell application id \"\(bundle)\" to create window with default profile command \"\(script.path)\""])
        try run("/usr/bin/open", ["-b", bundle])
    } else if homedTerminals.contains(bundle) {
        guard NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty else {
            throw Failure("\(bundle) is running; quit it first")
        }
        homedStarted = true
        try openWithOwnHome(bundle, folder: folder, script: script.path)
    } else {
        try run("/usr/bin/open", ["-b", bundle, script.path])
    }
    // Hyper names its window itself. No copy of it ran before this one, so the window is this run's.
    let target = Target(owner: .bundle(bundle), mark: bundle == "co.zeit.hyper" ? "" : mark)
    var ready = false
    for _ in 0..<50 where !ready {
        usleep(200_000)
        ready = FileManager.default.fileExists(atPath: folder.appendingPathComponent("ready").path) && (try? target.check()) != nil
    }
    guard ready else { throw Failure("the window under test did not open or cannot be recognised") }
    guard currentSource() == wantedSource else { throw Failure("input source changed to \(currentSource()) when the window opened") }
    usleep(500_000)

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
    // File names without digits: a digit after a letter is a VNI key.
    let vniCases = zip(["va", "vb", "vc", "vd", "ve"], vniLines).map { file, line in
        Case(name: file, steps: { try $0.line("echo \(line.1) > \(file)"); try $0.key(enter) }, marks: line.2.trimmingCharacters(in: .whitespaces), passive: line.1)
    }
    // The run's own abbreviations, typed into a command. Quotes keep `>=`, where it stays,
    // from being a redirection.
    let macroCases = [
        ("ma", "vn x", "Việt Nam x"), ("mb", "a1 x", "một x"), ("mc", "'x >= y'", "x ≥ y"), ("md", "ba1 x", "ba1 x"),
        ("me", "vieejt a1", "việt một"),
    ].map { file, keys, want in
        Case(name: file, steps: { try $0.line("echo \(keys) > \(file)"); try $0.key(enter) }, marks: want, passive: keys)
    }
    let languageCases = zip(["la", "lb", "lc", "ld"], languageLines).map { file, line in
        Case(name: file, steps: { try $0.language("echo \(line.1) > \(file)"); try $0.key(enter) }, marks: line.2, passive: "")
    }
    for test in Plain.mode == "switched" ? [listed] : Language.on ? languageCases : Macros.on ? macroCases : Method.vni ? vniCases : cases {
        try test.steps(target)
        usleep(700_000)
        let path = folder.appendingPathComponent(test.name).path
        let got = (try? String(contentsOfFile: path, encoding: .utf8))?.trimmingCharacters(in: .newlines)
        let want = expectMarks ? test.marks : test.passive
        // The strings are this tool's own test words, never a user's text.
        if got == want {
            print("case \(test.name): ok [\(want)]")
        } else if test.known {
            // Control characters are shown by number.
            let shown = got?.unicodeScalars.map { $0.value < 32 || $0.value == 127 ? "<\($0.value)>" : String($0) }.joined()
            print("case \(test.name): known limit, got [\(shown ?? "no file")] want [\(want)]")
        } else {
            print("case \(test.name): WRONG got [\(got ?? "no file")] want [\(want)]")
            status = 1
        }
    }
    try target.line("exit")
    try target.key(enter)
} catch {
    print("STOP: \(error)")
    status = 3
}
restore()
exit(max(status, Plain.end()))

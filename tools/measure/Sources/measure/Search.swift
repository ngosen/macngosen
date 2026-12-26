// Types into the search field of the system's Apps panel and reads the
// field back. Never presses Return: nothing is opened.

import AppKit
import ApplicationServices
import Carbon

let escape: CGKeyCode = 53

/// With `--spotlight` the panel is opened with the system's shortcut, as
/// Spotlight. Measured on macOS 27.3: the same process as the Apps panel.
let spotlight = CommandLine.arguments.contains("--spotlight")

func panelProcess() -> pid_t? {
    NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.campo").first?.processIdentifier
}

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

/// The panel's search field, only while the panel is on screen and holds
/// the keyboard for the whole system.
func searchField(of pid: pid_t) -> AXUIElement? {
    let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    guard windows.contains(where: { ($0[kCGWindowOwnerPID as String] as? Int) == Int(pid) }) else { return nil }
    guard let front = attribute(AXUIElementCreateSystemWide(), kAXFocusedApplicationAttribute),
        CFGetTypeID(front) == AXUIElementGetTypeID()
    else { return nil }
    var frontPid: pid_t = 0
    guard AXUIElementGetPid(front as! AXUIElement, &frontPid) == .success, frontPid == pid else { return nil }
    guard let focused = attribute(AXUIElementCreateApplication(pid), kAXFocusedUIElementAttribute),
        CFGetTypeID(focused) == AXUIElementGetTypeID()
    else { return nil }
    let field = focused as! AXUIElement
    guard attribute(field, kAXSubroleAttribute) as? String == "AXSearchField" else { return nil }
    return field
}

func runSearch(marks: Bool) -> Int32 {
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    let before = currentSource()
    var status: Int32 = 0
    var target: Target?
    do {
        try select(marks ? inputMethod : "com.apple.keylayout.ABC")
        let wanted = currentSource()
        // Opening toggles the panel: only when it is not already up.
        if panelProcess().flatMap(searchField) == nil {
            if spotlight {
                // The system's own shortcut; whether it opened the panel is
                // checked below before any letter is typed.
                try press(49, command: true)
            } else {
                try run("/usr/bin/open", ["-a", "Apps"])
            }
        }
        var pid: pid_t?
        for _ in 0..<40 where pid == nil {
            usleep(200_000)
            pid = panelProcess().flatMap { searchField(of: $0) != nil ? $0 : nil }
        }
        guard let pid else { throw Failure("the search panel did not open with its search field in focus") }
        let panel = Target(owner: .panel(pid), mark: "")
        target = panel
        usleep(800_000)
        // The field completes what is typed, and the first Backspace takes
        // the completion away, not a letter: that case says nothing here.
        for test in documentCases where test.name != "backspace" && test.name != "mark after the space" {
            guard currentSource() == wanted else { throw Failure("input source changed to \(currentSource())") }
            try panel.key(0, command: true)
            try panel.key(backspace)
            usleep(300_000)
            try test.steps(panel)
            usleep(700_000)
            guard let field = searchField(of: pid) else { throw Failure("the search panel lost the keyboard") }
            let got = attribute(field, kAXValueAttribute) as? String
            let want = marks ? test.marks : test.abc
            // The strings are this tool's own test words.
            if got == want {
                print("search \(test.name): ok [\(want)]")
            } else {
                print("search \(test.name): WRONG got [\(got ?? "unreadable")] want [\(want)]")
                status = 1
            }
        }
        try panel.key(0, command: true)
        try panel.key(backspace)
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    // Escape only into the panel itself.
    if let target, (try? target.check()) != nil {
        try? press(escape)
        usleep(600_000)
        if (try? target.check()) != nil { try? press(escape) }
    }
    if let previous = source(before) { TISSelectInputSource(previous) }
    return status
}

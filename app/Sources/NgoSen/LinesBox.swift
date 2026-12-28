import AppKit
import ApplicationServices
import CField
import os

/// Asks, through Accessibility, whether the box with the focus takes a text of several lines. Reads
/// its role and class names, and counts the characters after the caret. Asks only while the table has such a text, and never asks
/// the user for the permission.
enum LinesBox {
    /// Measured in these; how lines go in is decided in Rust.
    private static let applications: Set<String> = ["com.apple.TextEdit", "com.apple.Notes", "com.vng.zalo"]
    struct Place {
        let takesLines: Bool
        /// The caret has to be brought behind the text with pressed keys: how many characters stand
        /// after it. It stays the same while text is typed at the caret.
        let tail: Int?
        static let none = Place(takesLines: false, tail: nil)
    }
    /// More arrow keys than this are not pressed.
    private static let mostKeys = 100

    /// The table has a text of several lines.
    static var wanted = false

    private static var application: pid_t = 0
    private static var answer = Place.none
    private static var answered = Date.distantPast
    private static var asking = false
    /// Counts what may have moved the focus: an answer asked for before is about another box.
    private static var moves = 0
    private static var clicks = 0
    /// An application can move the focus by itself, which nothing announces.
    private static let lasts: TimeInterval = 1
    private static var timer: Timer?
    // The application may be waiting for a key to be handled: never asked on the main thread.
    private static let queue = DispatchQueue(label: "io.github.ngosen.inputmethod.lines")
    private static var described: (application: pid_t, at: Date) = (0, .distantPast)

    static func watch() {
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
        ) { _ in moved() }
        timer = Timer.scheduledTimer(withTimeInterval: lasts / 3, repeats: true) { _ in
            ask()
            if wanted { HeldKeys.compare() }
        }
    }

    static func place(in front: NSRunningApplication?, for bundle: String?) -> Place {
        guard let front, front.bundleIdentifier == bundle, application == front.processIdentifier, clicks == DocsPage.clicks, Date().timeIntervalSince(answered) < lasts else { return .none }
        return answer
    }

    /// The key just handled may move the focus.
    static func moved() {
        moves += 1
        answer = .none
        askSoon()
    }

    /// Asks once the application has had the key.
    static func askSoon() {
        guard wanted else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) { ask() }
    }

    private static func ask() {
        guard wanted, !asking, let front = NSWorkspace.shared.frontmostApplication, let bundle = front.bundleIdentifier,
            applications.contains(bundle), AXIsProcessTrusted()
        else { return }
        asking = true
        let (pid, asked, clicked) = (front.processIdentifier, moves, DocsPage.clicks)
        queue.async {
            let found = question(pid, bundle)
            DispatchQueue.main.async {
                asking = false
                guard asked == moves, clicked == DocsPage.clicks else { return }
                // No answer in time says nothing: the last one stands until it is too old.
                guard let found else { return }
                (application, answer, answered, clicks) = (pid, found, Date(), clicked)
                if UserDefaults.standard.bool(forKey: "DebugShapes") {
                    // Yes or no and a count, never text.
                    Logger(subsystem: "io.github.ngosen.inputmethod", category: "session")
                        .notice("lines: \(found.takesLines, privacy: .public) after the caret \(found.tail ?? -1, privacy: .public)")
                }
            }
        }
    }

    /// Runs on `queue` only. Nil when the application did not answer.
    private static func question(_ pid: pid_t, _ bundle: String) -> Place? {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.1)
        if !bundle.hasPrefix("com.apple."), described.application != pid || Date().timeIntervalSince(described.at) > 10 {
            // Electron describes its content only after this switch, some seconds later; a repeated
            // one starts that wait again.
            AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
            described = (pid, Date())
        }
        var focused: CFTypeRef?
        guard AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focused) == .success, let focused,
            CFGetTypeID(focused) == AXUIElementGetTypeID()
        else { return nil }
        described.at = Date()
        let element = focused as! AXUIElement
        var role: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, kAXRoleAttribute as CFString, &role) == .success, let role = role as? String else { return nil }
        var classes: CFTypeRef?
        AXUIElementCopyAttributeValue(element, "AXDOMClassList" as CFString, &classes)
        switch mnf_lines(bundle, ([role] + ((classes as? [String]) ?? [])).joined(separator: " ")) {
        case 1: return Place(takesLines: true, tail: nil)
        case 2: return tail(of: element).map { Place(takesLines: true, tail: $0) } ?? .none
        default: return .none
        }
    }

    /// Calls `then` once the box shows the text just written with its caret away from the end of
    /// it, or with `behind` once the caret has come to rest behind it, `tail` characters before the
    /// end. With several lines the count is one more than where the caret stands at the end (measured).
    /// Measured in Zalo: it draws itself anew some 0.1 s after the text went in and puts the caret in
    /// the first line; a caret moved before that is moved back. `length`: of the text without its
    /// line ends, some of which the answer leaves out.
    static func wait(length: Int, tail: Int, behind: Bool, then: @escaping () -> Void) {
        let (pid, start) = (application, Date())
        var before = -1
        func look() {
            let done = read(pid).map { count, caret in
                defer { before = caret }
                guard count >= length + tail else { return false }
                return behind ? caret >= length && count - caret >= tail && caret == before : count - caret != tail
            } ?? false
            // A box that leaves the caret where it belongs is not harmed by the keys either.
            if done || Date().timeIntervalSince(start) > 0.5 { return DispatchQueue.main.async(execute: then) }
            queue.asyncAfter(deadline: .now() + 0.015, execute: look)
        }
        queue.async(execute: look)
    }

    /// Runs on `queue` only: how long the text is and where the caret stands.
    private static func read(_ pid: pid_t) -> (count: Int, caret: Int)? {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.1)
        var focused: CFTypeRef?, count: CFTypeRef?, selected: CFTypeRef?
        var range = CFRange(location: -1, length: 0)
        guard AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focused) == .success, let focused,
            CFGetTypeID(focused) == AXUIElementGetTypeID()
        else { return nil }
        let element = focused as! AXUIElement
        guard AXUIElementCopyAttributeValue(element, kAXNumberOfCharactersAttribute as CFString, &count) == .success, let count = count as? Int,
            AXUIElementCopyAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, &selected) == .success, let selected,
            CFGetTypeID(selected) == AXValueGetTypeID(), AXValueGetValue(selected as! AXValue, .cfRange, &range)
        else { return nil }
        return (count, range.location)
    }

    /// How many characters stand after the caret, nil when another line does or it is not known.
    /// Nothing of the text is kept.
    private static func tail(of element: AXUIElement) -> Int? {
        var value: CFTypeRef?, selected: CFTypeRef?
        var range = CFRange(location: -1, length: 0)
        guard AXUIElementCopyAttributeValue(element, kAXValueAttribute as CFString, &value) == .success, let text = value as? NSString,
            AXUIElementCopyAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, &selected) == .success, let selected,
            CFGetTypeID(selected) == AXValueGetTypeID(), AXValueGetValue(selected as! AXValue, .cfRange, &range),
            range.length == 0, range.location >= 0, range.location <= text.length
        else { return nil }
        let after = text.substring(from: range.location)
        return after.contains { $0.isNewline } || after.count > mostKeys ? nil : after.count
    }
}

import AppKit
import ApplicationServices
import CField

/// Asks an Electron application, through Accessibility, what kind of box has
/// the focus. Its text client answers alike for an editor and a terminal;
/// only the element's class names tell them apart. Reads class names, never
/// text.
///
/// Measured: the application gives no answer while it waits for a key to be
/// handled. It is asked after each key and on a timer, and a key uses the
/// last answer.
enum FocusedBox {
    private static var described: pid_t = 0
    private static var watched: pid_t = 0
    private static var answer: UInt8?
    private static var timer: Timer?
    private static var answered = Date.distantPast
    /// Measured: now and then the application does not answer in time. One
    /// missed answer is not a move of the focus; the last one stands this long.
    private static let patience: TimeInterval = 1
    /// For diagnostics: -1 no permission, otherwise the last error number.
    private(set) static var status: Int32 = 0
    /// For diagnostics: how many characters the focused box said it holds.
    private(set) static var held: UInt32 = 0
    /// For diagnostics: where the focused box said its caret is.
    private(set) static var caret: Int = -1

    private static var bundles: Set<String> = []

    /// Starts asking as soon as one of these applications comes to the
    /// front, so that the answer is there before the first key. Measured:
    /// asked only from the first key on, the first word, at times a whole
    /// line, was typed before the box was known.
    static func watch(_ applications: Set<String>) {
        bundles = applications
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
        ) { _ in follow() }
        timer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { _ in follow() }
        follow()
    }

    private static func follow() {
        let front = NSWorkspace.shared.frontmostApplication
        guard let front, bundles.contains(front.bundleIdentifier ?? "") else {
            watched = 0
            answer = nil
            answered = .distantPast
            return
        }
        if watched != front.processIdentifier {
            watched = front.processIdentifier
            answer = nil
            answered = .distantPast
        }
        ask()
    }

    /// 1 editor, 2 terminal, 0 anything else, nil when not known.
    static func known(for pid: pid_t) -> UInt8? {
        watched == pid ? answer : nil
    }

    /// The key just handled may move the focus: nothing is known until the
    /// application has been asked again.
    static func forget() {
        answer = nil
        answered = .distantPast
    }

    /// Asks once the application has had the key.
    static func askSoon() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) { ask() }
    }

    // The question waits for the application, and the application may be
    // waiting for a key to be handled: it is never asked on the main thread.
    private static let queue = DispatchQueue(label: "io.github.ngosen.inputmethod.box")
    private static var asking = false

    private static func ask() {
        let pid = watched
        guard pid != 0, trusted() else {
            status = -1
            answer = nil
            return
        }
        guard !asking else { return }
        asking = true
        queue.async {
            let (error, kind, count, place) = question(pid)
            DispatchQueue.main.async {
                asking = false
                // The focus may have gone to another application meanwhile.
                guard watched == pid else { return }
                status = error
                held = count
                caret = place
                if let kind {
                    answer = kind
                    answered = Date()
                } else if Date().timeIntervalSince(answered) > patience {
                    answer = nil
                }
            }
        }
    }

    /// Runs on `queue` only.
    private static func question(_ pid: pid_t) -> (Int32, UInt8?, UInt32, Int) {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.1)
        if described != pid {
            // Electron describes its content only after this switch.
            AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
            described = pid
        }
        var focused: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focused)
        guard error == .success, let focused, CFGetTypeID(focused) == AXUIElementGetTypeID() else {
            // Ask for the switch again next time: the application may have
            // been restarted, or not be ready yet.
            described = 0
            return (error.rawValue, nil, 0, -1)
        }
        var classes: CFTypeRef?
        AXUIElementCopyAttributeValue(focused as! AXUIElement, "AXDOMClassList" as CFString, &classes)
        let joined = ((classes as? [String]) ?? []).joined(separator: " ")
        // How much the box holds, never what.
        var held: CFTypeRef?
        AXUIElementCopyAttributeValue(focused as! AXUIElement, kAXNumberOfCharactersAttribute as CFString, &held)
        let count = UInt32(clamping: (held as? Int) ?? 0)
        var selected: CFTypeRef?
        var range = CFRange(location: -1, length: 0)
        if AXUIElementCopyAttributeValue(focused as! AXUIElement, kAXSelectedTextRangeAttribute as CFString, &selected) == .success,
            let selected, CFGetTypeID(selected) == AXValueGetTypeID()
        {
            AXValueGetValue(selected as! AXValue, .cfRange, &range)
        }
        return (0, joined.withCString { mnf_box_kind($0, count, Int64(range.location)) }, count, range.location)
    }

    /// Whether this input method may ask about and press keys in other
    /// applications.
    static func allowed() -> Bool {
        trusted()
    }

    /// The user is asked once; after that the switch in System Settings
    /// decides, and nothing is shown again.
    private static func trusted() -> Bool {
        if AXIsProcessTrusted() { return true }
        let asked = "AskedAccessibility"
        if !UserDefaults.standard.bool(forKey: asked) {
            UserDefaults.standard.set(true, forKey: asked)
            _ = AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
        }
        return false
    }
}

import AppKit
import CField

/// Asks a browser, through Accessibility, whether its focus is in a Google Docs document. Reads
/// the window's title and roles, never text, and keeps only the answer.
///
/// Never asks the user for the permission: without it the document is typed in another way.
enum DocsPage {
    private static var browser: pid_t = 0
    private static var answer = false
    private static var asked = Date.distantPast
    private static var asking = false
    private static let queue = DispatchQueue(label: "io.github.ngosen.inputmethod.docs")
    /// The page can take the focus by itself, which nothing announces.
    private static let lasts: TimeInterval = 1

    static func watch(_ applications: Set<String>) {
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
        ) { _ in moved() }
        // Where the click was is not looked at.
        NSEvent.addGlobalMonitorForEvents(matching: .leftMouseDown) { _ in
            clicks += 1
            moved()
        }
        browsers = applications
        // A page that has just loaded announces nothing either. Measured: asked from the first key
        // on, the first word in Firefox was typed before the document was known.
        timer = Timer.scheduledTimer(withTimeInterval: lasts, repeats: true) { _ in ask() }
        moved()
    }
    private static var browsers: Set<String> = []
    private static var timer: Timer?

    /// Counts the clicks: where the text cannot be read, a click is the only sign that the caret
    /// moved.
    private(set) static var clicks = 0

    static func known(for pid: pid_t) -> Bool {
        if browser != pid || Date().timeIntervalSince(asked) > lasts { ask() }
        return browser == pid && answer
    }

    /// The focus may have moved, or be about to: a new tab takes a moment. The old answer stands
    /// until the new one is there, some 50 ms later.
    static func moved() {
        for delay in [0.03, 0.15, 0.4] { DispatchQueue.main.asyncAfter(deadline: .now() + delay) { ask() } }
    }

    // The browser may be waiting for a key to be handled: never asked on the main thread.
    private static func ask() {
        guard let front = NSWorkspace.shared.frontmostApplication, browsers.contains(front.bundleIdentifier ?? ""), AXIsProcessTrusted() else {
            answer = false
            return
        }
        guard !asking else { return }
        asking = true
        let pid = front.processIdentifier
        queue.async {
            let found = question(pid)
            DispatchQueue.main.async {
                asking = false
                // One missed answer is not a move of the focus; the next key asks again.
                guard let found else { return }
                asked = Date()
                browser = pid
                answer = found
            }
        }
    }

    /// On `queue` only: the browser last asked to describe its page.
    private static var woken: (pid: pid_t, at: Date) = (0, .distantPast)

    /// Runs on `queue` only. nil: the browser did not answer in time, or not yet.
    private static func question(_ pid: pid_t) -> Bool? {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.1)
        var window: CFTypeRef?
        var title: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute as CFString, &window)
        guard error != .cannotComplete else { return nil }
        guard error == .success, let window, CFGetTypeID(window) == AXUIElementGetTypeID(),
            AXUIElementCopyAttributeValue(window as! AXUIElement, kAXTitleAttribute as CFString, &title) == .success,
            let title = title as? String, mnf_docs_page(title, "") == 1
        else { return false }
        var focused: CFTypeRef?
        let missing = AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focused)
        guard missing != .cannotComplete else { return nil }
        var roles: [String] = []
        if missing == .success, let focused, CFGetTypeID(focused) == AXUIElementGetTypeID() {
            var element = focused as! AXUIElement
            for _ in 0..<32 {
                var role: CFTypeRef?
                guard AXUIElementCopyAttributeValue(element, kAXRoleAttribute as CFString, &role) == .success, let name = role as? String else { return nil }
                roles.append(name)
                // Not further up: a Chromium browser whose application is asked for its role
                // starts describing its pages, which costs it time.
                if name == "AXWebArea" || name == "AXWindow" { break }
                var parent: CFTypeRef?
                guard AXUIElementCopyAttributeValue(element, kAXParentAttribute as CFString, &parent) == .success, let parent,
                    CFGetTypeID(parent) == AXUIElementGetTypeID()
                else { break }
                element = parent as! AXUIElement
            }
        }
        if roles == ["AXWindow"] {
            // Measured: Firefox names only the window until its application is asked for its
            // role; from then on it describes the page, but not its own address bar. So the
            // window means "not known yet" at first and "not the page" later.
            if woken.pid != pid {
                woken = (pid, Date())
                var role: CFTypeRef?
                AXUIElementCopyAttributeValue(app, kAXRoleAttribute as CFString, &role)
            }
            return Date().timeIntervalSince(woken.at) < lasts ? nil : false
        }
        let path: String = roles.joined(separator: " ")
        return mnf_docs_page(title, path) == 1
    }
}

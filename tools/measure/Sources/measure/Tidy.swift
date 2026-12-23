import AppKit

/// Leaves the machine as it was found: closes the windows an application
/// gained during a run, and quits the application if the run started it.
/// Also after a stop, when the run's own closing step did not happen.
final class Tidy {
    private let bundle: String
    private let wasRunning: Bool
    private let before: [AXUIElement]

    init(bundle: String) {
        self.bundle = bundle
        wasRunning = !NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty
        before = Tidy.windows(of: bundle)
    }

    private static func windows(of bundle: String) -> [AXUIElement] {
        NSRunningApplication.runningApplications(withBundleIdentifier: bundle).flatMap { app -> [AXUIElement] in
            var value: CFTypeRef?
            AXUIElementCopyAttributeValue(AXUIElementCreateApplication(app.processIdentifier), kAXWindowsAttribute as CFString, &value)
            return value as? [AXUIElement] ?? []
        }
    }

    private static func button(_ title: String, in element: AXUIElement, depth: Int = 0) -> AXUIElement? {
        var role: CFTypeRef?
        AXUIElementCopyAttributeValue(element, kAXRoleAttribute as CFString, &role)
        var name: CFTypeRef?
        AXUIElementCopyAttributeValue(element, kAXTitleAttribute as CFString, &name)
        if role as? String == "AXButton", name as? String == title { return element }
        guard depth < 12 else { return nil }
        var children: CFTypeRef?
        AXUIElementCopyAttributeValue(element, kAXChildrenAttribute as CFString, &children)
        for child in children as? [AXUIElement] ?? [] {
            if let found = button(title, in: child, depth: depth + 1) { return found }
        }
        return nil
    }

    func finish() {
        usleep(500_000)
        for window in Tidy.windows(of: bundle) where !before.contains(where: { CFEqual($0, window) }) {
            // Safari offers to save the test page's made-up password and
            // keeps the window until answered: declined, nothing is saved.
            if let decline = Tidy.button("Not Now", in: window) {
                AXUIElementPerformAction(decline, kAXPressAction as CFString)
                usleep(700_000)
            }
            var button: CFTypeRef?
            AXUIElementCopyAttributeValue(window, kAXCloseButtonAttribute as CFString, &button)
            if let button { AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString) }
        }
        guard !wasRunning else { return }
        usleep(500_000)
        for app in NSRunningApplication.runningApplications(withBundleIdentifier: bundle) { app.terminate() }
        // An application still quitting hands the keyboard to another one
        // when it goes: the next run must not start before that.
        for _ in 0..<50 where !NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty { usleep(100_000) }
        usleep(500_000)
    }
}

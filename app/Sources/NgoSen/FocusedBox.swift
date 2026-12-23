import ApplicationServices
import CField
import Foundation

/// Asks an Electron application, through Accessibility, what kind of box has
/// the focus. Its text client answers alike for an editor and a terminal;
/// only the element's class names tell them apart. Reads class names, never
/// text.
enum FocusedBox {
    private static var described: pid_t = 0

    /// 1 editor, 2 terminal, 0 anything else, nil when the question cannot
    /// be asked or gets no answer.
    static func kind(of pid: pid_t) -> UInt8? {
        guard pid != 0, trusted() else { return nil }
        let app = AXUIElementCreateApplication(pid)
        // A key waits for this answer.
        AXUIElementSetMessagingTimeout(app, 0.1)
        if described != pid {
            // Electron describes its content only after this switch.
            AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
            described = pid
        }
        var focused: CFTypeRef?
        guard AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focused) == .success,
            let focused, CFGetTypeID(focused) == AXUIElementGetTypeID()
        else {
            // Ask for the switch again next time: the application may have
            // been restarted under the same number, or not be ready yet.
            described = 0
            return nil
        }
        var classes: CFTypeRef?
        AXUIElementCopyAttributeValue(focused as! AXUIElement, "AXDOMClassList" as CFString, &classes)
        let joined = ((classes as? [String]) ?? []).joined(separator: " ")
        return joined.withCString { mnf_box_kind($0) }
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

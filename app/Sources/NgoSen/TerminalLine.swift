import ApplicationServices

/// Reads the line up to the caret in the terminal box with the focus, through Accessibility. The
/// text is judged for a hidden prompt and neither kept nor logged.
enum TerminalLine {
    // Never on the main thread: the application may be waiting for a key to be handled.
    private static let queue = DispatchQueue(label: "io.github.ngosen.inputmethod.line")
    private static let longest = 400

    static func read(_ pid: pid_t, then: @escaping ([UInt16]?) -> Void) {
        queue.async {
            let line = question(pid)
            DispatchQueue.main.async { then(line) }
        }
    }

    private static func question(_ pid: pid_t) -> [UInt16]? {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.1)
        guard let focused = value(app, kAXFocusedUIElementAttribute), CFGetTypeID(focused) == AXUIElementGetTypeID() else { return nil }
        let box = focused as! AXUIElement
        AXUIElementSetMessagingTimeout(box, 0.1)
        guard value(box, kAXRoleAttribute) as? String == kAXTextAreaRole,
            let selected = value(box, kAXSelectedTextRangeAttribute), CFGetTypeID(selected) == AXValueGetTypeID()
        else { return nil }
        var caret = CFRange()
        guard AXValueGetValue(selected as! AXValue, .cfRange, &caret), caret.length == 0, caret.location > 0 else { return nil }
        let length = min(longest, caret.location)
        var before = CFRange(location: caret.location - length, length: length)
        guard let range = AXValueCreate(.cfRange, &before) else { return nil }
        var text: CFTypeRef?
        guard AXUIElementCopyParameterizedAttributeValue(box, kAXStringForRangeParameterizedAttribute as CFString, range, &text) == .success,
            let text = text as? String
        else { return nil }
        let units = Array(text.utf16)
        return Array(units[((units.lastIndex(of: 0x0A) ?? -1) + 1)...])
    }

    private static func value(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var value: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
    }
}

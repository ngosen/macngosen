// A window with three fields whose real values are written to a file, so a
// run can compare what a field holds with what was typed. A password field
// shows only dots; its value is read here, inside the process that owns it.

import AppKit

final class FixtureDelegate: NSObject, NSApplicationDelegate {
    let folder: URL
    let mark: String
    var window: NSWindow!
    var fields: [String: NSTextField] = [:]
    // A text view: a field that cannot be edited does not take the caret.
    var readOnly: NSTextView!
    var last = ""

    init(folder: String, mark: String) {
        self.folder = URL(fileURLWithPath: folder)
        self.mark = mark
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 200, y: 400, width: 520, height: 190), styleMask: [.titled], backing: .buffered, defer: false)
        window.title = mark
        let plain = NSTextField(frame: NSRect(x: 20, y: 130, width: 480, height: 28))
        let secure = NSSecureTextField(frame: NSRect(x: 20, y: 80, width: 480, height: 28))
        readOnly = NSTextView(frame: NSRect(x: 20, y: 30, width: 480, height: 28))
        readOnly.isEditable = false
        readOnly.isSelectable = true
        fields = ["plain": plain, "secure": secure]
        for field in fields.values {
            // Typing is measured, not the system's own corrections.
            field.isAutomaticTextCompletionEnabled = false
            window.contentView?.addSubview(field)
        }
        window.contentView?.addSubview(readOnly)
        reset()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        Timer.scheduledTimer(withTimeInterval: 0.04, repeats: true) { [weak self] _ in self?.tick() }
        try? "\(getpid())".write(to: folder.appendingPathComponent("ready"), atomically: true, encoding: .utf8)
    }

    func reset() {
        fields["plain"]?.stringValue = ""
        fields["secure"]?.stringValue = ""
        readOnly.string = "chi doc"
    }

    func focused() -> String {
        // The first responder of a field being edited is its shared editor.
        let responder = window.firstResponder
        if responder === readOnly { return "readonly" }
        let owner = (responder as? NSText)?.delegate as? NSTextField
        return fields.first { $0.value === owner }?.key ?? ""
    }

    func tick() {
        let command = folder.appendingPathComponent("command")
        if let text = try? String(contentsOf: command, encoding: .utf8) {
            try? FileManager.default.removeItem(at: command)
            // "reset <field>": empty the fields and put the caret in one.
            let words = text.split(separator: " ").map(String.init)
            if words.first == "reset" { reset() }
            if let name = words.last { window.makeFirstResponder(name == "readonly" ? readOnly : fields[name]) }
        }
        let state: [String: Any] = [
            "at": Date().timeIntervalSince1970, "key": window.isKeyWindow && NSApp.isActive, "focus": focused(),
            "plain": fields["plain"]!.stringValue, "secure": fields["secure"]!.stringValue, "readonly": readOnly.string,
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: state) else { return }
        try? data.write(to: folder.appendingPathComponent("state"), options: .atomic)
    }
}

func runFixture(folder: String, mark: String) -> Never {
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let delegate = FixtureDelegate(folder: folder, mark: mark)
    app.delegate = delegate
    app.run()
    exit(0)
}

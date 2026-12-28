import AppKit
import CField
import Carbon
import os

/// Vietnamese or English, one state for all applications: the key that switches, and the V or E
/// on the menu bar.
///
/// The key is caught among the keys typed, so it needs a text field. Measured on macOS 27.3: a hot
/// key of the system is taken from the application but never handed to an input method's process.
final class LanguageSwitch: NSObject {
    static let shared = LanguageSwitch()
    private let log = Logger(subsystem: "io.github.ngosen.inputmethod", category: "switch")

    private var icon: NSStatusItem?
    private var selected = false
    /// The state last acted on.
    private var vietnamese = Settings.vietnamese

    private static let watched = [Settings.vietnameseKey, Settings.plainKey, Stored.rulesKey]

    func start() {
        for name in Self.watched { Stored.defaults.addObserver(self, forKeyPath: name, options: [], context: nil) }
        DistributedNotificationCenter.default().addObserver(
            self, selector: #selector(sourceChanged),
            name: Notification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String), object: nil,
            suspensionBehavior: .deliverImmediately)
        NSWorkspace.shared.notificationCenter.addObserver(
            self, selector: #selector(applicationChanged), name: NSWorkspace.didActivateApplicationNotification, object: nil)
        sourceChanged()
    }

    override func observeValue(
        forKeyPath keyPath: String?, of object: Any?, change: [NSKeyValueChangeKey: Any]?, context: UnsafeMutableRawPointer?
    ) {
        DispatchQueue.main.async { self.update() }
    }

    @objc private func applicationChanged() { update() }

    /// Also called as a session starts: word of a switch to this input method can come late.
    @objc func sourceChanged() {
        let now = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
        let id = TISGetInputSourceProperty(now, kTISPropertyInputSourceID).map {
            Unmanaged<CFString>.fromOpaque($0).takeUnretainedValue() as String
        }
        // The whole identifier: the release's is the beginning of the development build's.
        selected = id == Bundle.main.bundleIdentifier
        update()
    }

    @objc func toggle() {
        Settings.toggleVietnamese()
        update()
    }

    /// Whether the application in front is switched off.
    private var frontIsOff: Bool {
        guard let bundle = NSWorkspace.shared.frontmostApplication?.bundleIdentifier else { return false }
        return Settings.isOff(in: bundle)
    }

    /// Brings the open word and the icon in line with what is stored and selected.
    func update() {
        if vietnamese != Settings.vietnamese {
            vietnamese.toggle()
            log.notice("typing: \(self.vietnamese ? "Vietnamese" : "English", privacy: .public)")
            InputController.languageChanged()
        }
        show(off: frontIsOff)
    }

    private func show(off: Bool) {
        guard selected else {
            icon?.isVisible = false
            return
        }
        let item = icon ?? NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        if icon == nil {
            item.autosaveName = "Language"
            item.button?.target = self
            item.button?.action = #selector(toggle)
            icon = item
        }
        item.isVisible = true
        item.button?.image = vietnamese ? Self.v : Self.e
        // Neither language is typed by this input method there.
        item.button?.appearsDisabled = off
        let state = vietnamese ? "đang gõ tiếng Việt" : "đang gõ tiếng Anh"
        item.button?.toolTip = off ? "Ngó Sen đang tắt trong ứng dụng này" : "Ngó Sen \(state). Bấm để đổi."
        item.button?.setAccessibilityLabel("Ngó Sen: \(off ? "tắt trong ứng dụng này" : state)")
    }

    private static let v = letter("V", filled: true)
    private static let e = letter("E", filled: false)

    /// A letter in a box as in the system's input menu: cut out of a full box, or in an outline.
    private static func letter(_ text: String, filled: Bool) -> NSImage {
        let image = NSImage(size: NSSize(width: 18, height: 16), flipped: false) { all in
            let box = NSBezierPath(roundedRect: all.insetBy(dx: 0.75, dy: 0.75), xRadius: 3.5, yRadius: 3.5)
            NSColor.black.set()
            box.lineWidth = 1.5
            box.stroke()
            if filled { box.fill() }
            let font = NSFont.systemFont(ofSize: 11.5, weight: .bold)
            let drawn = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: NSColor.black])
            if filled { NSGraphicsContext.current?.compositingOperation = .destinationOut }
            // Centered by the capital's height: the line's box has room for descenders.
            let at = NSPoint(x: all.midX - drawn.size().width / 2, y: all.midY - font.capHeight / 2 + font.descender - 0.5)
            drawn.draw(at: at)
            return true
        }
        image.isTemplate = true
        return image
    }
}

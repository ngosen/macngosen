import AppKit
import CField
import Carbon
import os

/// Vietnamese or English, one state for all applications: the key that switches, and the V or E
/// on the menu bar.
///
/// The key is a hot key of the system and not one caught among typed keys, so it also works where
/// the application takes its shortcuts first or no text field has the focus. It is held only while
/// this input method is selected and the application in front is not switched off: a remote
/// desktop's keys belong to the other computer.
final class LanguageSwitch: NSObject {
    static let shared = LanguageSwitch()
    private let log = Logger(subsystem: "io.github.ngosen.inputmethod", category: "switch")

    private var icon: NSStatusItem?
    private var hotKey: EventHotKeyRef?
    private var selected = false
    /// The state last acted on.
    private var vietnamese = Settings.vietnamese

    private static let watched = [Settings.vietnameseKey, Settings.switchKey, Settings.plainKey, Stored.rulesKey]

    func start() {
        for name in Self.watched { Stored.defaults.addObserver(self, forKeyPath: name, options: [], context: nil) }
        var pressed = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(
            GetApplicationEventTarget(),
            { _, _, _ in
                LanguageSwitch.shared.toggle()
                return noErr
            }, 1, &pressed, nil, nil)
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

    /// Brings the open word, the key and the icon in line with what is stored and selected.
    func update() {
        if vietnamese != Settings.vietnamese {
            vietnamese.toggle()
            log.notice("typing: \(self.vietnamese ? "Vietnamese" : "English", privacy: .public)")
            InputController.languageChanged()
        }
        let off = frontIsOff
        hold(selected && !off && Stored.meaning(Settings.switchKey) == "option+z")
        show(off: off)
    }

    private func hold(_ wanted: Bool) {
        if wanted, hotKey == nil {
            let id = EventHotKeyID(signature: 0x4E47_5345, id: 1)
            let status = RegisterEventHotKey(UInt32(kVK_ANSI_Z), UInt32(optionKey), id, GetApplicationEventTarget(), 0, &hotKey)
            if status != noErr { log.error("switch key refused: \(status, privacy: .public)") }
        } else if !wanted, let key = hotKey {
            UnregisterEventHotKey(key)
            hotKey = nil
        }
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
        let state = vietnamese ? "Đang gõ tiếng Việt" : "Đang gõ tiếng Anh"
        item.button?.toolTip = off ? "Ngó Sen đang tắt trong ứng dụng này" : "\(state). Bấm để đổi."
        item.button?.setAccessibilityLabel("Ngó Sen: \(off ? "tắt trong ứng dụng này" : state.lowercased())")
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

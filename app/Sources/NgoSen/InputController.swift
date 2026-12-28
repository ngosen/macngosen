import CField
import Carbon
import InputMethodKit
import os

// Events only: an input method sees passwords, so no key or text is ever logged.
private let log = Logger(subsystem: "io.github.ngosen.inputmethod", category: "session")

private let returnKeys: Set<UInt16> = [36, 76]
private let backspace: UInt16 = 51

@objc(NgoSenInputController)
final class InputController: IMKInputController {
    // One per input session: the word being typed and whether edits are banned.
    private let field = mnf_new()
    // For terminals that give nothing to read.
    private let console = mnf_console_new()
    private let pressed = mnf_pressed_new()
    private let standIn = mnf_standin_new()

    deinit {
        passwordWatch?.invalidate()
        mnf_free(field)
        mnf_console_free(console)
        mnf_pressed_free(pressed)
        mnf_standin_free(standIn)
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        #if FAULTS
            fault = UserDefaults.standard.string(forKey: "Fault") ?? ""
        #endif
        mnf_activated(field)
        Stored.note(accessibility: AXIsProcessTrusted())
        // "Show password" activates a session with the password under the
        // caret; the ban of the session before it would be gone.
        // Not in a terminal: its prompts come and go on one line, and the
        // line after a prompt is an ordinary command line.
        let client = (sender as? IMKTextInput)?.bundleIdentifier() ?? ""
        #if FAULTS
            let forgetful = PasswordWatch.shared.tainted() && faulted("no-memory")
        #else
            let forgetful = false
        #endif
        // The memory is about the application in front. A system panel
        // floating above it, such as the Apps search, is another program.
        // Only a client known to be another program is let off: a process
        // without a bundle identifier cannot be told apart and stays covered.
        let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? ""
        let elsewhere = !front.isEmpty && !client.isEmpty && front != client
        if !forgetful, !elsewhere, !Self.terminals.contains(client), PasswordWatch.shared.tainted() {
            mnf_password_seen(field)
            log.notice("session starts banned: password prompt seen in this application")
        }
        mnf_console_forget(console)
        lastRefusal = 0
        // Keys must arrive as Latin letters whatever layout was in use.
        (sender as? IMKTextInput)?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.ABC")
        log.notice("session activated")
        LanguageSwitch.shared.sourceChanged()
        watchForPassword()
    }

    // Keys may not reach an input method while a password field has the
    // focus, so the signal is also looked for between keys.
    private var passwordWatch: Timer?

    private func watchForPassword() {
        passwordWatch?.invalidate()
        notePassword()
        passwordWatch = Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { [weak self] _ in self?.notePassword() }
    }

    #if FAULTS
        // Deliberate defects, one at a time, for proving that the measuring
        // tool sees each. Never compiled into an ordinary build.
        private var fault = ""
        private var passed = 0

        private func faulted(_ name: String) -> Bool {
            guard fault == name else { return false }
            log.notice("fault executed: \(name, privacy: .public)")
            return true
        }
    #endif

    private func notePassword() {
        #if FAULTS
            if fault == "no-password" { return }
        #endif
        if passwordSignal() == 1 {
            mnf_password_seen(field)
            // Nor is the sentence before it kept for the word typed next.
            if composing.isEmpty { mnf_console_forget(console) }
        }
    }

    override func deactivateServer(_ sender: Any!) {
        log.notice("session deactivated")
        if let client = sender as? IMKTextInput { commitComposing(in: client) }
        composing = ""
        takeOver = false
        passwordWatch?.invalidate()
        passwordWatch = nil
        // Leaving ends the sentence, which is what the word store learns from.
        mnf_moved(field)
        mnf_learned_save()
        super.deactivateServer(sender)
    }

    /// When the last key went through, and whether this one came after a
    /// pause long enough for a click or the page to have changed the text.
    private var lastKey = Date.distantPast
    private var idle = true
    private static let pause: TimeInterval = 1

    /// The application is on the user's list of those to type in without marks.
    private var plain = false

    private func isPlain(_ bundle: String) -> Bool {
        #if FAULTS
            if faulted("ignore-plain") { return false }
        #endif
        return Settings.isOff(in: bundle)
    }

    /// Nothing remembered describes the text any more. The bans a password
    /// or a wrong edit left stay.
    private func forget(in client: IMKTextInput) {
        commitComposing(in: client)
        mnf_console_forget(console)
        mnf_pressed_forget(pressed)
        mnf_moved(field)
        // A first letter remembered is no longer the character before the caret.
        mnf_standin_broke(standIn)
        afterLetter = false
        lastTyped = nil
    }

    /// Modifiers are asked for too: a tap of Control alone keeps the word as it is shown.
    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask.keyDown.rawValue | NSEvent.EventTypeMask.flagsChanged.rawValue)
    }

    private var heldModifiers: NSEvent.ModifierFlags = []
    /// Key presses, clicks and scrolls up to the last change of modifiers.
    private var inputsBefore: UInt64 = 0

    /// Tells the field which modifier went down or up; which key it was is never logged.
    private func modifiersChanged(_ event: NSEvent) {
        let now = event.modifierFlags.intersection([.control, .shift, .command, .option])
        // Clicks and shortcuts the application took are not seen here, only counted by the system.
        let inputs = [CGEventType.keyDown, .leftMouseDown, .rightMouseDown, .otherMouseDown, .scrollWheel]
            .reduce(UInt64(0)) { $0 + UInt64(CGEventSource.counterForEventType(.combinedSessionState, eventType: $1)) }
        let clicked = inputs != inputsBefore
        inputsBefore = inputs
        var locks = false
        let ms = UInt64(max(0, event.timestamp) * 1000)
        for (flag, key) in [(NSEvent.ModifierFlags.control, UInt8(1)), (.shift, 2), (.command, 0), (.option, 0)]
        where now.contains(flag) != heldModifiers.contains(flag) {
            // Another modifier going up says nothing about a tap.
            if key == 0, !now.contains(flag) { continue }
            // Control held for a click or a scroll is no tap.
            if clicked, !now.contains(flag) { _ = mnf_modifier(field, 0, 1, ms) }
            if mnf_modifier(field, key, now.contains(flag) ? 1 : 0, ms) == 1 { locks = true }
        }
        // With Option or Command held first, a tap of Control or Shift is not that key alone.
        if !now.subtracting(heldModifiers).isEmpty, !now.isDisjoint(with: [.option, .command]) { _ = mnf_modifier(field, 0, 1, ms) }
        heldModifiers = now
        if locks { lockWord() }
        let tapped = mnf_switch_tap(
            now.contains(.option) ? 1 : 0, now.contains(.shift) ? 1 : 0, now.isDisjoint(with: [.control, .command]) ? 0 : 1, inputs, ms)
        if tapped == 1, Stored.meaning(Settings.switchKey) == "option+shift", !Settings.isOff(in: client()?.bundleIdentifier() ?? "") {
            LanguageSwitch.shared.toggle()
        }
    }

    /// The last key went to a field that is edited in place.
    private var inPlace = false

    /// The lock key was tapped: the word stays as shown, or is swapped with its keys where the
    /// field can be read and edited at once.
    private func lockWord() {
        guard let client = client(), !plain, Settings.vietnamese else { return }
        if !inPlace || Self.lagging.contains(client.bundleIdentifier() ?? "") || electron { return mnf_lock(field, console) }
        if type(.lock, in: client) { log.notice("lock key: word swapped") }
    }

    /// iTerm2 sends a key on to the shell although it was taken, unless text came of it (measured,
    /// and read in its source). An invisible character held as marked text for that moment counts
    /// as text and never reaches the shell.
    private func hideKey(from client: IMKTextInput) {
        let bundle = client.bundleIdentifier() ?? ""
        guard Self.consoles.contains(bundle) || Self.erasing.contains(bundle) || Self.leaking.contains(bundle) else { return }
        let nowhere = NSRange(location: NSNotFound, length: 0)
        client.setMarkedText("\u{200B}", selectionRange: NSRange(location: 1, length: 0), replacementRange: nowhere)
        // Once this key has been answered, and long before a hand presses the next.
        DispatchQueue.main.async { client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0), replacementRange: nowhere) }
    }

    /// Z with Option alone, when that is the key chosen. Caps Lock does not matter.
    private func isSwitchKey(_ event: NSEvent) -> Bool {
        let flags = event.modifierFlags
        return mnf_switch_key(
            Stored.lines(), flags.contains(.option) ? 1 : 0, flags.isDisjoint(with: [.shift, .control, .command]) ? 0 : 1) == 1
    }

    /// Control+F9 as chosen: the selection converted in place. Read and written through the
    /// client, so nothing passes through the clipboard. True when the key is the chosen one,
    /// also when nothing was replaced: it is then not the application's.
    private func convertSelection(_ event: NSEvent, in client: IMKTextInput) -> Bool {
        let flags = event.modifierFlags
        let stored = Stored.lines()
        guard mnf_convert_key(stored, flags.contains(.shift) ? 1 : 0, flags.contains(.option) ? 1 : 0, flags.contains(.command) ? 1 : 0) != 0
        else { return false }
        // Why nothing was replaced is logged as a step, never as text.
        func stay(_ why: StaticString) -> Bool {
            log.notice("convert key: nothing replaced, \(String(describing: why), privacy: .public)")
            NSSound.beep()
            return true
        }
        let range = client.selectedRange()
        guard range.location != NSNotFound, range.length > 0, range.length <= 100_000 else { return stay("no selection") }
        guard let chosen = client.attributedSubstring(from: range)?.string, !chosen.isEmpty else { return stay("selection not readable") }
        guard let raw = mnf_convert_selection(stored, chosen) else { return stay("unchanged") }
        defer { mnf_string_free(raw) }
        forget(in: client)
        client.insertText(String(cString: raw), replacementRange: range)
        log.notice("convert key: selection replaced")
        return true
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        if let event, event.type == .flagsChanged {
            // Measured in VS Code: a shortcut pressed while a word is marked text is lost, a save
            // included. The word is committed as Command or Control goes down, before the key.
            if !composing.isEmpty, !event.modifierFlags.intersection([.command, .control]).isEmpty, let client = sender as? IMKTextInput {
                commitComposing(in: client)
                mnf_console_forget(console)
            }
            modifiersChanged(event)
            return false
        }
        guard let event, event.type == .keyDown, let client = sender as? IMKTextInput else { return false }
        // Keys this input method pressed itself: the application's, untouched.
        // Measured in Chrome: switching the keyboard ends no session, so a
        // word left as marked text stayed open and was committed at the
        // next key seen, after what the other keyboard had typed.
        KeyboardSwitches.left = { [weak self] in
            guard let self, !self.composing.isEmpty, let client = self.client() else { return }
            self.commitComposing(in: client)
        }
        if switches != KeyboardSwitches.count {
            // Keys typed with another keyboard were not seen here: nothing
            // remembered describes the text any more. Some clients announce
            // neither the end nor the start of a session.
            switches = KeyboardSwitches.count
            forget(in: client)
        }
        if event.keyCode == 101, event.modifierFlags.contains(.control), convertSelection(event, in: client) {
            return true
        }
        // The arrow keys that bring the caret behind a template.
        if HeldKeys.moving { return false }
        HeldKeys.keyArrived()
        if isOwn(event) {
            if shapes { log.notice("own key") }
            return false
        }
        // Before the line: keys that wait there keep the language they were typed in.
        if event.keyCode == 6, isSwitchKey(event), !Settings.isOff(in: client.bundleIdentifier() ?? "") {
            // Held down it does not flicker between the two.
            if !event.isARepeat { LanguageSwitch.shared.toggle() }
            hideKey(from: client)
            return true
        }
        var lineKey = LineKey(event, typed: typedKey(event))
        lineKey.english = !Settings.vietnamese
        if !Self.line.idle {
            let answer = Self.line.meet(lineKey) { step($0) }
            if shapes { log.notice("line: \(Self.name(answer), privacy: .public) held \(Self.line.waiting, privacy: .public) idle \(Self.line.idle, privacy: .public)") }
            switch answer {
            case .user: break
            case .pass: return false
            case .taken: return true
            case .insert(let text):
                if !text.isEmpty { client.insertText(text, replacementRange: NSRange(location: NSNotFound, length: 0)) }
                return true
            }
        }
        let bundle = client.bundleIdentifier() ?? ""
        Settings.refresh(for: bundle)
        let listed = isPlain(bundle) || !Settings.vietnamese
        if listed != plain {
            // Keys typed while the application was listed were not followed.
            plain = listed
            forget(in: client)
            // The focus may have moved meanwhile: the box is asked again.
            FocusedBox.forget()
            log.notice("plain: \(listed ? "on" : "off", privacy: .public)")
        }
        if listed { return false }
        if case .char? = typedKey(event) { LinesBox.askSoon() } else if event.keyCode != backspace { LinesBox.moved() }
        idle = Date().timeIntervalSince(lastKey) > Self.pause
        lastKey = Date()
        inPlace = false
        if Self.consoles.contains(client.bundleIdentifier() ?? "") {
            defer { readLine() }
            return typeInConsole(event, client: client)
        }
        if Self.erasing.contains(bundle) {
            commitComposing(in: client)
            return typeInConsole(event, client: client, helper: true, led: Self.dropsLeadingErase.contains(bundle))
        }
        let leaks = Self.leaking.contains(bundle)
        if leaks || Self.pressed.contains(where: { bundle.hasPrefix($0) }) {
            var allowed = FocusedBox.allowed()
            #if FAULTS
                if faulted("no-accessibility") { allowed = false }
            #endif
            if allowed {
                commitComposing(in: client)
                return typeInConsole(event, client: client, pressing: true, leaks: leaks)
            }
            // No keys can be pressed there without the permission: the word is composed.
            return typeInStandIn(event, client: client, always: true, terminal: true) ?? false
        }
        var untold = Self.boxes.contains(client.bundleIdentifier() ?? "") && !FocusedBox.allowed()
        #if FAULTS
            if Self.boxes.contains(client.bundleIdentifier() ?? ""), faulted("no-accessibility") { untold = true }
        #endif
        if untold {
            // Editor or terminal cannot be told apart: only a composed word is right in both.
            // It follows the rules of a terminal, where a command line may be at stake.
            // No edit in place follows, which the terminal would take as added text.
            return typeInStandIn(event, client: client, always: true, terminal: true) ?? false
        }
        if Self.boxes.contains(client.bundleIdentifier() ?? "") {
            let front = NSWorkspace.shared.frontmostApplication
            let told = front?.bundleIdentifier == client.bundleIdentifier() ? FocusedBox.known(for: front?.processIdentifier ?? 0) : nil
            let settled = mnf_box_settled(told.map { Int8($0) } ?? -1, box.map { Int8($0) } ?? -1, midWord ? 1 : 0)
            let kind = settled < 0 ? nil : UInt8(settled)
            if shapes {
                log.notice(
                    "box: kind \(settled, privacy: .public) told \(told.map { Int($0) } ?? -1, privacy: .public) status \(FocusedBox.status, privacy: .public) held \(FocusedBox.held, privacy: .public) caret \(FocusedBox.caret, privacy: .public)"
                )
            }
            // A shortcut, Escape or a function key may move the focus to
            // another box before the next key.
            let plain = event.modifierFlags.intersection([.command, .control, .option, .function]).isEmpty && event.keyCode != 53
            if !plain { FocusedBox.forget() }
            FocusedBox.askSoon()
            if !plain {
                midWord = false
            } else if case .char(let scalar)? = typedKey(event) {
                midWord = scalar.properties.isAlphabetic
            } else if event.keyCode != backspace {
                midWord = false
            }
            // A word begun as marked text ends as marked text, whatever becomes known meanwhile.
            if !composing.isEmpty, plain { return typeInStandIn(event, client: client, always: true, terminal: true) ?? false }
            if kind != box {
                // Another box: nothing remembered describes it.
                commitComposing(in: client)
                mnf_console_forget(console)
                mnf_pressed_forget(pressed)
                mnf_moved(field)
                box = kind
            }
            switch kind {
            case 1: break
            case 2:
                #if FAULTS
                    if faulted("erase-text") { return typeInConsole(event, client: client, helper: true) }
                #endif
                return typeInConsole(event, client: client, pressing: true, leaks: true)
            default:
                #if FAULTS
                    if faulted("erase-text") { return typeInConsole(event, client: client, helper: true) }
                #endif
                // Not known which box it is: composed, as without the permission.
                return typeInStandIn(event, client: client, always: true, terminal: true) ?? false
            }
        }
        #if FAULTS
            if (client.bundleIdentifier() ?? "").hasPrefix("dev.warp."), faulted("warp-erase") {
                return typeInConsole(event, client: client)
            }
        #endif
        let running = NSWorkspace.shared.frontmostApplication
        let likeChrome = !Self.boxes.contains(bundle) && running?.bundleIdentifier == bundle && ElectronApp.likeChrome(running)
        if likeChrome != electron {
            // Its files have just been searched: what was typed by the other rules is forgotten.
            electron = likeChrome
            mnf_moved(field)
        }
        let chromium = Self.chromium.contains(client.bundleIdentifier() ?? "")
        var everywhere = mnf_composes_everywhere(chromium ? 1 : 0, AXIsProcessTrusted() ? 1 : 0) != 0
        #if FAULTS
            if chromium, faulted("no-accessibility") { everywhere = true }
        #endif
        // Nothing has to be composed where the address bar is known without the permission.
        if Self.barNamesNothing.contains(bundle) { everywhere = false }
        if Self.browserFamilies.contains(client.bundleIdentifier() ?? "") {
            let front = NSWorkspace.shared.frontmostApplication
            // A shortcut, Tab, Escape or a function key may move the focus.
            if !event.modifierFlags.intersection([.command, .control]).isEmpty || [48, 53].contains(event.keyCode) { DocsPage.moved() }
            var docs = !everywhere && front?.bundleIdentifier == client.bundleIdentifier() && DocsPage.known(for: front?.processIdentifier ?? 0)
            #if FAULTS
                if faulted("no-accessibility") { docs = false }
            #endif
            if docs != inDocs {
                inDocs = docs
                commitComposing(in: client)
                mnf_console_forget(console)
                mnf_moved(field)
                if shapes { log.notice("docs: \(docs, privacy: .public)") }
            }
            if docs { return typePressed(event) }
        }
        // Not in an editor known by its class: measured, VS Code gives the caret as 1 for a few keys
        // after a file was opened, which looks like a stand-in, and the file's first letter was replaced.
        if !Self.boxes.contains(bundle), Self.lagging.contains(bundle) || Self.gecko.contains(bundle),
            let handled = typeInStandIn(event, client: client, everywhere: everywhere)
        {
            return handled
        }
        inPlace = true
        guard let key = typedKey(event) else {
            mnf_standin_broke(standIn)
            afterLetter = false
            plainLetters = 0
            if shapes {
                // Which modifiers and how many characters, never which key.
                log.notice(
                    "untyped: flags \(event.modifierFlags.intersection(.deviceIndependentFlagsMask).rawValue, privacy: .public) characters \(event.characters?.unicodeScalars.count ?? -1, privacy: .public)"
                )
            }
            // Backspace shortens the word, which the next read shows. Any
            // other key may move the caret.
            if event.keyCode == backspace {
                // Right after a word end that wrote an abbreviation out, Backspace brings it back.
                let plain = event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty
                if plain, mnf_can_take_back(field) == 1, type(.backspace, in: client) { return true }
                mnf_erased(field)
            } else {
                mnf_moved(field)
            }
            AddressBar.forget()
            return false
        }
        let edited = type(key, shift: event.modifierFlags.contains(.shift), in: client)
        if case .char(let scalar) = key, !edited {
            // Typed as it is: perhaps the first letter of a word in a
            // field that turns out to be a stand-in.
            let letter = scalar.properties.isAlphabetic
            mnf_standin_typed(standIn, letter && !afterLetter ? 1 : 0)
            afterLetter = letter
            lastTyped = scalar
            plainLetters = letter ? plainLetters + 1 : 0
        } else {
            mnf_standin_broke(standIn)
            afterLetter = false
            // An edit at a letter leaves a word that is not composed from here.
            if case .char(let scalar) = key, scalar.properties.isAlphabetic { plainLetters = 2 } else { plainLetters = 0 }
        }
        return edited
    }

    // MARK: A word composed as marked text

    /// The word being typed where the field shows a stand-in for its text
    /// (Google Docs): the application holds it as marked text until it ends.
    private var composing = ""
    /// The next marked text replaces the one character before the caret.
    private var takeOver = false
    private var afterLetter = false
    /// Letters of the word at the caret that the usual route typed as they are; more than one
    /// is not counted apart.
    private var plainLetters = 0
    private var lastTyped: Unicode.Scalar?

    private func showComposing(in client: IMKTextInput) {
        let end = composing.utf16.count
        let over = takeOver ? NSRange(location: 0, length: 1) : NSRange(location: NSNotFound, length: 0)
        takeOver = false
        client.setMarkedText(
            NSAttributedString(string: composing, attributes: [.markedClauseSegment: 0]),
            selectionRange: NSRange(location: end, length: 0), replacementRange: over)
    }

    /// Lets the engine end the word as a space would (a word that is not
    /// Vietnamese goes back to its keys) without typing the space.
    private func endComposedWord() {
        var out = MnfText()
        guard !composing.isEmpty, mnf_composed_key(console, 0x20, 0, &out) == MNF_REPLACE else { return }
        defer { mnf_edit_free(out.text, out.len) }
        for unit in String(utf16CodeUnits: out.text, count: out.len).unicodeScalars {
            if unit.value == 0x7F { if !composing.isEmpty { composing.removeLast() } } else { composing.unicodeScalars.append(unit) }
        }
        if composing.hasSuffix(" ") { composing.removeLast() }
    }

    private func commitComposing(in client: IMKTextInput) {
        guard !composing.isEmpty else { return }
        client.insertText(composing, replacementRange: NSRange(location: NSNotFound, length: 0))
        composing = ""
        // The usual route did not see this word.
        plainLetters = 0
        mnf_moved(field)
    }

    // The items macOS shows under the input source in its input menu.
    override func menu() -> NSMenu! {
        let bundle = client()?.bundleIdentifier() ?? ""
        Settings.refresh(for: bundle)
        let menu = NSMenu()
        let vietnamese = NSMenuItem(title: "Gõ tiếng Việt", action: #selector(toggleVietnamese(_:)), keyEquivalent: "")
        vietnamese.state = Settings.vietnamese ? .on : .off
        menu.addItem(vietnamese)
        menu.addItem(.separator())
        for (index, name) in Settings.methods.enumerated() {
            let item = NSMenuItem(title: name, action: #selector(chooseMethod(_:)), keyEquivalent: "")
            item.tag = index
            item.state = index == Settings.method ? .on : .off
            menu.addItem(item)
        }
        menu.addItem(.separator())
        let tone = NSMenuItem(title: "Bỏ dấu kiểu mới (oà, uý)", action: #selector(toggleTone(_:)), keyEquivalent: "")
        tone.state = Settings.modernTone ? .on : .off
        menu.addItem(tone)
        menu.addItem(.separator())
        let off = NSMenuItem(
            title: bundle.isEmpty ? "Tắt trong ứng dụng này" : "Tắt trong \(Settings.name(of: bundle))",
            action: bundle.isEmpty ? nil : #selector(toggleOff(_:)), keyEquivalent: "")
        off.state = Settings.isOff(in: bundle) ? .on : .off
        menu.addItem(off)
        menu.addItem(.separator())
        menu.addItem(NSMenuItem(title: "Cài đặt…", action: #selector(openSettings(_:)), keyEquivalent: ""))
        if let version = UpdateCheck.offered {
            menu.addItem(NSMenuItem(title: "Đã có Ngó Sen \(version)…", action: #selector(openRelease(_:)), keyEquivalent: ""))
        }
        return menu
    }

    /// InputMethodKit hands a dictionary that holds the item chosen.
    private func chosen(_ sender: Any?) -> NSMenuItem? {
        (sender as? [AnyHashable: Any])?[kIMKCommandMenuItemName] as? NSMenuItem ?? sender as? NSMenuItem
    }

    @objc private func chooseMethod(_ sender: Any?) {
        guard let item = chosen(sender) else { return }
        Settings.choose(method: item.tag, in: client()?.bundleIdentifier() ?? "")
        log.notice("settings: method \(Settings.method, privacy: .public)")
    }

    @objc private func toggleTone(_ sender: Any?) {
        Settings.toggleModernTone()
        Settings.refresh(for: client()?.bundleIdentifier() ?? "")
        log.notice("settings: modern tone \(Settings.modernTone ? 1 : 0, privacy: .public)")
    }

    @objc private func toggleVietnamese(_ sender: Any?) {
        LanguageSwitch.shared.toggle()
    }

    @objc private func openSettings(_ sender: Any?) {
        SettingsWindow.open()
    }

    @objc private func openRelease(_ sender: Any?) {
        if let version = UpdateCheck.offered, let page = UpdateCheck.page(of: version) { NSWorkspace.shared.open(page) }
    }

    @objc private func toggleOff(_ sender: Any?) {
        guard let bundle = client()?.bundleIdentifier() else { return }
        Settings.toggleOff(in: bundle)
        log.notice("settings: off here \(Settings.isOff(in: bundle) ? 1 : 0, privacy: .public)")
        LanguageSwitch.shared.update()
    }

    override func commitComposition(_ sender: Any!) {
        if let client = sender as? IMKTextInput, !composing.isEmpty {
            commitComposing(in: client)
            mnf_console_forget(console)
        }
    }

    override func cancelComposition() {
        composing = ""
        mnf_console_forget(console)
        super.cancelComposition()
    }

    override func composedString(_ sender: Any!) -> Any! {
        composing as NSString
    }

    override func originalString(_ sender: Any!) -> NSAttributedString! {
        NSAttributedString(string: "")
    }

    /// A key past the composed words: of what it typed, only a `/` at a word start matters to them.
    private func passed(_ event: NSEvent) {
        switch typedKey(event) {
        case .char(let scalar)?: mnf_console_passed(console, scalar.value)
        case .enter?: mnf_console_passed(console, 0x0A)
        default: mnf_console_forget(console)
        }
    }

    /// nil: the field describes its text, the key goes the usual way.
    /// `everywhere`: the application is composed whatever its answers say,
    /// wherever it has a caret. `always`: the same, and nothing is ever edited in place.
    /// `terminal`: the application is a terminal, which need not name a caret.
    private func typeInStandIn(
        _ event: NSEvent, client: IMKTextInput, everywhere: Bool = false, always: Bool = false, terminal: Bool = false
    ) -> Bool? {
        let selection = client.selectedRange()
        let hasCaret = selection.location != NSNotFound || terminal
        let before = hasCaret && !terminal ? textBefore(selection.location, units: Int(MNF_READ_UTF16), in: client) : nil
        // While a word is composed the stand-in counts the marked text
        // too: its answers say nothing then, and are not asked for.
        var look = !composing.isEmpty || always ? 1 : everywhere ? 0 : mnf_standin_look(
            standIn, hasCaret ? 1 : 0, UInt64(hasCaret ? selection.location : 0), UInt64(hasCaret ? selection.length : 0),
            before?.count ?? 0)
        if shapes { log.notice("stand-in: look \(look, privacy: .public) composing \(self.composing.utf16.count, privacy: .public)") }
        // Nothing here can be read back: a password signal of any kind
        // stops this path, as in a terminal.
        // In a terminal a ban ends with the prompt: its shell is asked at every key.
        var closed = IsSecureEventInputEnabled() || (mnf_banned(field) != 0 && !terminal) || passwordSignal() != 0
        if always {
            // Marked text is drawn on screen: at a prompt that hides input it would show the
            // password.
            let front = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
            let holder = mnf_tty_holder(front)
            // A terminal whose shells are not found cannot be asked, and counts as hiding.
            closed = closed || (holder == 0 ? terminal : mnf_app_hides_input(holder) != 0)
            if composing.isEmpty {
                guard hasCaret, !closed, case .char(let scalar)? = typedKey(event),
                    scalar.properties.isAlphabetic || (!terminal && ("0"..."9").contains(scalar))
                else {
                    if closed { mnf_console_forget(console) } else { passed(event) }
                    return false
                }
            }
        }
        if everywhere, composing.isEmpty {
            // A word is composed from its start, or from its first letter
            // typed as it is. Every other key is the usual route's, which
            // also knows when a password ban ends.
            let unmodified = event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty
            if event.keyCode == backspace, unmodified, hasCaret, !closed, selection.length == 0,
                mnf_composed_can_take_back(console) == 1, let before
            {
                // Right after a word end that changed the word: the edit that brings the
                // keys back, and the Backspace goes through after it.
                var out = MnfText()
                var delete = 0
                let units = Array(before.utf16)
                let verdict = units.withUnsafeBufferPointer { mnf_composed_take_back(console, $0.baseAddress, $0.count, &delete, &out) }
                if verdict == MNF_REPLACE {
                    defer { mnf_edit_free(out.text, out.len) }
                    client.insertText(
                        String(utf16CodeUnits: out.text, count: out.len),
                        replacementRange: NSRange(location: selection.location - delete, length: delete))
                    plainLetters = 0
                    mnf_moved(field)
                    return false
                }
            }
            guard hasCaret, !closed, case .char(let scalar)? = typedKey(event),
                scalar.properties.isAlphabetic || ("0"..."9").contains(scalar), plainLetters <= 1
            else {
                // A key the composed words do not follow: nothing is brought back after it.
                if closed { mnf_console_forget(console) } else { passed(event) }
                return nil
            }
            look = plainLetters == 1 ? 2 : 1
        }
        guard look != 0, !closed else {
            if !composing.isEmpty {
                commitComposing(in: client)
                mnf_console_forget(console)
                mnf_moved(field)
            }
            return closed && look != 0 ? false : nil
        }
        guard case .char(var scalar)? = typedKey(event) else {
            if event.keyCode == backspace, !composing.isEmpty {
                composing.removeLast()
                mnf_console_erased(console)
                if composing.isEmpty {
                    // An empty marked text ends the composition.
                    client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
                } else {
                    showComposing(in: client)
                }
                return true
            }
            // Enter, Tab, arrows, shortcuts, and Backspace into text that
            // is already the document's: the word is finished first, and
            // what was typed before cannot be reopened.
            if everywhere, event.keyCode != backspace { endComposedWord() }
            let ended = !composing.isEmpty
            let bundle = client.bundleIdentifier() ?? ""
            commitComposing(in: client)
            mnf_console_forget(console)
            if terminal, case .enter? = typedKey(event) { _ = mnf_console_enter(console, 0, nil) }
            if ended, Self.endsWhenCleared.contains(where: { bundle.hasPrefix($0) }) {
                client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
            }
            // Composed everywhere, the usual route follows this key as any other.
            return everywhere ? nil : false
        }
        if everywhere, scalar.properties.isAlphabetic || ("0"..."9").contains(scalar),
            let capital = Unicode.Scalar(mnf_composed_letter(field, scalar.value)), capital.value != 0
        {
            // The capital that starts a sentence: composed as the key typed.
            scalar = capital
        }
        var out = MnfText()
        if look == 2, composing.isEmpty, let first = lastTyped {
            // The first letter is in the document already: the marked text
            // takes its place.
            mnf_console_forget(console)
            _ = everywhere ? mnf_composed_key(console, first.value, 0, &out) : mnf_word_key(console, first.value, terminal ? 1 : 0, &out)
            composing = String(Character(first))
            takeOver = true
        }
        let plainSpace: UInt8 = scalar == " " && !event.modifierFlags.contains(.shift) ? 1 : 0
        let verdict = everywhere ? mnf_composed_key(console, scalar.value, plainSpace, &out) : mnf_word_key(console, scalar.value, terminal ? 1 : 0, &out)
        if verdict == MNF_REPLACE {
            defer { mnf_edit_free(out.text, out.len) }
            for unit in String(utf16CodeUnits: out.text, count: out.len).unicodeScalars {
                if unit.value == 0x7F { if !composing.isEmpty { composing.removeLast() } } else { composing.unicodeScalars.append(unit) }
            }
        } else {
            composing.unicodeScalars.append(scalar)
        }
        // A word ends at anything that is not a letter or a digit.
        if let last = composing.last, !(last.isLetter || last.isNumber) {
            // The usual route types the key that ended the word, so that it
            // has seen every key that is not part of a word.
            let hands = (everywhere || always) && !takeOver && last.unicodeScalars.count == 1 && last.unicodeScalars.first == scalar && composing.count > 1
            if hands { composing.removeLast() }
            if takeOver {
                showComposing(in: client)
            }
            commitComposing(in: client)
            // After a key handed on, the memory goes on: the Backspace right after may bring
            // the word back.
            if hands { return always ? false : nil }
            mnf_console_forget(console)
        } else {
            showComposing(in: client)
        }
        return true
    }

    // Applications whose answers do not describe the text at the caret and
    // that have no other way to type. None at present.
    private static let distrusted: Set<String> = []

    // Families of applications built on one engine. In each, only the
    // first names were measured here; the rest are taken to behave alike
    // because they are the same engine, which beats the rule for unknown
    // applications that was measured to be wrong for that engine. The
    // lists of names follow XKey's (github.com/xmannv/xkey, MIT).

    /// Measured in Safari.
    private static let webkit: Set<String> = [
        "com.apple.Safari",
        "com.apple.SafariTechnologyPreview", "com.kagi.kagimacOS", "com.duckduckgo.macos.browser",
        "com.sigmaos.sigmaos.macos",
    ]

    /// Measured in Firefox: it answers like Safari, but shows an edit a few milliseconds late.
    private static let gecko: Set<String> = [
        "org.mozilla.firefox",
        "org.mozilla.firefoxdeveloperedition", "org.mozilla.nightly", "org.waterfoxproject.waterfox",
        "io.gitlab.librewolf-community.librewolf", "one.ablaze.floorp", "org.torproject.torbrowser",
        "net.mullvad.mullvadbrowser", "app.zen-browser.zen",
    ]

    /// Measured in Chrome and Edge.
    private static let chromium: Set<String> = [
        "com.google.Chrome", "com.microsoft.edgemac",
        "com.google.Chrome.beta", "com.google.Chrome.canary", "org.chromium.Chromium",
        "com.microsoft.edgemac.Beta", "com.microsoft.edgemac.Dev", "com.microsoft.edgemac.Canary",
        "com.brave.Browser", "com.brave.Browser.beta", "com.brave.Browser.nightly",
        "com.vivaldi.Vivaldi", "com.vivaldi.Vivaldi.snapshot", "ru.yandex.desktop.yandex-browser",
        "com.opera.Opera", "com.operasoftware.Opera", "com.operasoftware.OperaGX", "com.operasoftware.OperaAir",
        "com.opera.OperaNext", "company.thebrowser.Browser", "company.thebrowser.Arc", "company.thebrowser.dia",
        "com.pushplaylabs.sidekick", "ai.perplexity.comet", "com.openai.atlas", "net.imput.helium",
    ]

    static let browserFamilies = chromium.union(gecko)

    /// Measured: the address bar does not name what a page names. Not Vivaldi, which draws its bar
    /// as a page, nor a browser with a bar of its own that was not measured.
    private static let barNamesNothing: Set<String> = [
        "com.google.Chrome", "com.google.Chrome.beta", "com.google.Chrome.canary", "org.chromium.Chromium",
        "com.microsoft.edgemac", "com.microsoft.edgemac.Beta", "com.microsoft.edgemac.Dev", "com.microsoft.edgemac.Canary",
        "com.brave.Browser", "com.brave.Browser.beta", "com.brave.Browser.nightly",
        "com.operasoftware.Opera", "net.imput.helium",
    ]
    /// Read in Chromium's source and measured: a page names the attributes it takes in marked text,
    /// this one among them, and the browser's own boxes do not. Needs no permission.
    private static func isPage(_ client: IMKTextInput) -> Bool {
        (client.validAttributesForMarkedText() ?? []).contains { $0 as? String == "NSTextInputReplacementRangeAttributeName" }
    }

    /// Measured in VS Code.
    private static let code: Set<String> = [
        "com.microsoft.VSCode",
        "com.microsoft.VSCodeInsiders", "com.vscodium.codium", "com.todesktop.230313mzl4w4u92",  // Cursor
    ]

    /// Measured: asked for the one character after the caret, these answer
    /// whenever there is one, and only then. Their length is always 0.
    private static let browsers = webkit.union(gecko).union(chromium).union(code)

    /// Chrome and Edge answer like Safari but a step behind the page: after
    /// a page empties a field they still describe the old text.
    private static let lagging = chromium.union(code)

    /// Measured: VS Code's editor answers with two letters after the caret
    /// at the end of an empty file, at every key. The answer is not asked
    /// for; the word typed here and the text before the caret decide.
    private static let nothingAfter = code

    /// Measured: after an edit VS Code answers with the text as it was
    /// until a key goes through to it, however long that takes.
    private static let keepsOldAnswer = code

    private static let refusals = [
        "none", "banned", "secure input", "password", "no document access", "no caret", "text before unreadable",
        "text after unreadable", "selection", "inside a word", "word too long", "detached mark", "edit pending",
        "distrusted application", "hidden input", "word not typed here",
    ]
    private var lastRefusal: UInt32 = 0

    /// `defaults write <bundle id> DebugShapes -bool true`, read when a session is activated.
    // Read at each use: some clients send keys to a session that was never
    // announced as activated.
    private var shapes: Bool { UserDefaults.standard.bool(forKey: "DebugShapes") }

    /// Logs the row of the decision table that stopped a key, once per change.
    private func noteRefusal(in client: IMKTextInput) {
        let refusal = mnf_refusal(field)
        guard refusal != lastRefusal else { return }
        lastRefusal = refusal
        let name = Int(refusal) < Self.refusals.count ? Self.refusals[Int(refusal)] : "unknown"
        log.notice("refusal: \(name, privacy: .public) in \(client.bundleIdentifier() ?? "?", privacy: .public)")
    }

    private var unreadable = false

    /// The application gives no text before the caret: where the caret is says why, as an answer
    /// can be limited to the text around it. Said once, and once more when it answers again.
    private func noteUnreadable(_ now: Bool, caret: Int, in client: IMKTextInput) {
        guard now != unreadable else { return }
        unreadable = now
        log.notice(
            "text before the caret: \(now ? "no answer" : "answered again", privacy: .public), caret \(caret, privacy: .public) asked \(min(caret, Int(MNF_READ_UTF16)), privacy: .public) in \(client.bundleIdentifier() ?? "?", privacy: .public)")
    }

    /// The same for a terminal typed by memory: said once, and once more when marks come back.
    private var terminalKept: String?

    private func noteTerminal(_ reason: String?, in client: IMKTextInput) {
        guard reason != terminalKept else { return }
        terminalKept = reason
        log.notice("terminal: \(reason ?? "marks again", privacy: .public) in \(client.bundleIdentifier() ?? "?", privacy: .public)")
    }

    private static func trailingLetters(_ text: String?) -> Int {
        guard let text else { return -1 }
        return text.unicodeScalars.reversed().prefix { CharacterSet.letters.contains($0) }.count
    }

    /// What kind of character ends the text, never the character itself.
    private static func lastClass(_ text: String?) -> String {
        guard let last = text?.unicodeScalars.last else { return "none" }
        if CharacterSet.letters.contains(last) { return "letter" }
        if CharacterSet.newlines.contains(last) { return "newline" }
        if CharacterSet.whitespaces.contains(last) { return "space" }
        return "other"
    }

    // Terminals whose answers about their text cannot be used, and that take
    // an erase character handed over as text for a Backspace. iTerm2 3.7.2
    // ignores the range of an edit. Warp is not here: it drops the erase
    // characters, so a rewrite would leave both spellings on the line.
    private static let consoles: Set<String> = ["com.googlecode.iterm2"]

    /// Measured: VS Code's editor and its terminal answer alike as text
    /// clients, and an edit in the terminal adds text without removing any.
    /// Which box has the focus is asked through Accessibility; without that
    /// permission nothing is rewritten there.
    static let boxes = code

    /// Terminals that take no rewriting as text: the old end of the word is
    /// removed with Backspace keys pressed for the user, which needs the
    /// permission to control other applications. Without it the word is
    /// composed as marked text. Matched by the start of the bundle
    /// identifier. Measured.
    private static let pressed: [String] = ["dev.warp."]
    /// Terminals that type the key an edit was made for although it was taken, as VS Code's
    /// does. Measured in all.
    private static let leaking: Set<String> = ["org.alacritty", "io.alacritty", "com.raphaelamorim.rio"]
    /// Takes text that holds erase characters and sends it to the shell as it is, so an edit
    /// needs no permission. Measured in all.
    private static let erasing: Set<String> = [
        "com.cmuxterm.app", "com.mitchellh.ghostty", "net.kovidgoyal.kitty", "com.github.wez.wezterm", "co.zeit.hyper", "org.tabby",
    ]
    /// Read in their sources and measured: these look at the first character only.
    private static let dropsLeadingErase: Set<String> = ["com.mitchellh.ghostty", "net.kovidgoyal.kitty"]

    /// Measured, and read in their sources: these drop a key other than Space that ends a composed word.
    /// Built on winit: the key goes through once the marked text has been cleared after the commit.
    private static let endsWhenCleared = ["org.alacritty", "io.alacritty", "com.raphaelamorim.rio"]
    /// Marks the keys pressed here, so that they are not taken for typing.
    private static let ownKeys: Int64 = 0x4E67_6F53
    private var box: UInt8?
    /// The last key went to an Electron application typed into as Chrome is.
    private var electron = false
    /// The last key in such a box was a letter: the next one goes on with its word.
    private var midWord = false
    private var switches = KeyboardSwitches.count

    // Applications that are terminals, whichever way they are typed into.
    private static let terminals: Set<String> = ["com.apple.Terminal", "com.googlecode.iterm2"]

    private func typeInConsole(_ event: NSEvent, client: IMKTextInput, pressing: Bool = false, leaks: Bool = false, helper: Bool = false, led: Bool = false) -> Bool {
        // Secure Input held by anyone stops this path: who holds it is not
        // reported reliably, and nothing here can be read back to check.
        let open = !IsSecureEventInputEnabled()
        guard case .char(let scalar)? = typedKey(event), open else {
            if shapes {
                log.notice(
                    "console pass: secure \(!open, privacy: .public) flags \(event.modifierFlags.intersection(.deviceIndependentFlagsMask).rawValue, privacy: .public) characters \(event.characters?.unicodeScalars.count ?? -1, privacy: .public)"
                )
            }
            // Enter, Tab, arrows and shortcuts change the line in ways the
            // memory cannot follow. Backspace only shortens it.
            if !open { noteTerminal("secure input", in: client) }
            if event.keyCode == backspace, open {
                mnf_console_erased(console)
                // With a modifier it takes more than one character.
                if event.modifierFlags.intersection([.command, .control, .option]).isEmpty { mnf_pressed_typed(pressed, 0) } else { mnf_pressed_forget(pressed) }
            } else if case .enter? = typedKey(event), open {
                mnf_pressed_forget(pressed)
                var back = MnfText()
                let front = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
                // Only the plain Enter can be sent as text: a program may tell it from Shift+Enter.
                let plain = event.keyCode == 36 && !event.modifierFlags.contains(.shift)
                let restores = plain && Self.consoles.contains(client.bundleIdentifier() ?? "")
                if (restores ? mnf_console_enter(console, front, &back) : mnf_console_enter(console, front, nil)) == MNF_REPLACE {
                    defer { mnf_edit_free(back.text, back.len) }
                    // Measured in iTerm2: a key that text came of does not reach the shell, so Enter
                    // is sent with the text.
                    client.insertText(
                        String(utf16CodeUnits: back.text, count: back.len) + "\r", replacementRange: NSRange(location: NSNotFound, length: 0))
                    return true
                }
            } else {
                mnf_console_forget(console)
                mnf_pressed_forget(pressed)
            }
            return false
        }
        // Keys go to the application in front; only its terminals can be at
        // a hidden prompt for them.
        let front = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
        // An application that keeps its terminals in a helper: ask the helper.
        let app = pressing || helper ? mnf_tty_holder(front) : front
        if shapes {
            var counts = [UInt32](repeating: 0, count: 4)
            let listed = mnf_tty_census(app, &counts)
            log.notice(
                "terminals: listed \(listed, privacy: .public) other \(counts[0], privacy: .public) showing \(counts[1], privacy: .public) hiding \(counts[2], privacy: .public) unreadable \(counts[3], privacy: .public)"
            )
        }
        var out = MnfText()
        let verdict = mnf_console_key(console, scalar.value, app, &out)
        if shapes { log.notice("console key: verdict \(verdict, privacy: .public)") }
        switch mnf_console_kept(console) {
        case 1: noteTerminal("hidden input", in: client)
        case 2: noteTerminal("terminals unknown", in: client)
        default: if verdict == MNF_REPLACE { noteTerminal(nil, in: client) }
        }
        guard verdict == MNF_REPLACE else {
            // Kept back at a prompt that hides input, or may: what was typed is forgotten.
            if pressing, mnf_console_kept(console) == 0 { mnf_pressed_typed(pressed, scalar.value) } else { mnf_pressed_forget(pressed) }
            return false
        }
        defer { mnf_edit_free(out.text, out.len) }
        if pressing {
            // Measured, byte by byte: VS Code's terminal types the key that
            // caused the edit although it was taken here. One more Backspace
            // removes it.
            guard box == 2 else {
                press(String(utf16CodeUnits: out.text, count: out.len), leaks: leaks)
                return true
            }
            // Where pressed keys were never seen to come back, each edit is pressed as it comes.
            if !pressedReturn || Date().timeIntervalSince(pressedAt) > pressedLife { mnf_pressed_forget(pressed) }
            var due = MnfText()
            // xterm.js types a key as it goes down, but leaves a space and A to Z to an event that
            // does not come for a key taken here.
            let typed = leaks && scalar != " " && !("A"..."Z").contains(scalar)
            if mnf_pressed_edit(pressed, typed ? scalar.value : 0, out.text, out.len, &due) == MNF_REPLACE { pressDue(due) }
            return true
        }
        // Erase characters, then the new end of the word, typed as if by hand. `led`: the key itself
        // goes first and is erased too, for terminals that drop text starting with an erase character.
        client.insertText(
            (led ? "\(scalar)\u{7F}" : "") + String(utf16CodeUnits: out.text, count: out.len), replacementRange: NSRange(location: NSNotFound, length: 0))
        return true
    }

    /// Counts the reads asked for: only the latest one is of use.
    private var lineReads = 0

    /// With the Accessibility permission the terminal shows whether what is typed appears: read
    /// soon after the key, and again for a program or a remote machine that answers late.
    private func readLine() {
        guard AXIsProcessTrusted(), let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier else { return }
        lineReads += 1
        let read = lineReads
        for delay in [10, 60, 300] {
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(delay)) { [weak self] in
                guard let self, lineReads == read else { return }
                TerminalLine.read(pid) { [weak self] line in
                    guard let self, lineReads == read else { return }
                    guard let line else { return mnf_console_screen(console, nil, 0) }
                    mnf_console_screen(console, line, line.count)
                }
            }
        }
    }

    /// Measured: the mark on a pressed key does not survive the way back to
    /// this input method. The keys pressed are also remembered in order, for
    /// a short while, and recognised as they return.
    private var pressedBackspaces = 0
    private var pressedText: String?
    private var pressedAt = Date.distantPast
    /// Seconds. Longer where the keys are followed: a busy VS Code keeps them waiting.
    private var pressedLife = 0.5

    private func pressDue(_ due: MnfText) {
        press(String(utf16CodeUnits: due.text, count: due.len), letters: true)
        mnf_edit_free(due.text, due.len)
    }

    private var pressedReturn = false

    private func isOwn(_ event: NSEvent) -> Bool {
        if event.cgEvent?.getIntegerValueField(.eventSourceUserData) == Self.ownKeys { return true }
        guard Date().timeIntervalSince(pressedAt) < pressedLife else {
            pressedBackspaces = 0
            pressedText = nil
            return false
        }
        let plain = event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty
        if pressedBackspaces > 0, event.keyCode == backspace, plain {
            pressedBackspaces -= 1
            pressedReturn = true
            var due = MnfText()
            if mnf_pressed_back(pressed, &due) == MNF_REPLACE {
                log.notice("pressed keys: overtaken, put right")
                pressDue(due)
            }
            return true
        }
        if pressedBackspaces == 0, let text = pressedText, event.characters == text {
            pressedText = nil
            return true
        }
        return false
    }

    /// The keys go to a Google Docs document, with the permission to press keys.
    private var inDocs = false

    /// A key as the application sees it.
    private struct LineKey: Equatable {
        let code: UInt16
        let flags: UInt
        /// What it types, for the engine.
        let char: UInt32?
        /// Pressed after the switch to English, perhaps while keys before it still wait.
        var english = false

        static func == (one: LineKey, other: LineKey) -> Bool {
            one.code == other.code && one.flags == other.flags && one.char == other.char
        }

        init(code: UInt16, flags: UInt = 0) {
            self.code = code
            self.flags = flags
            char = nil
        }

        init(_ event: NSEvent, typed: TypedKey?) {
            code = event.keyCode
            var held = event.modifierFlags.intersection([.capsLock, .shift, .control, .option, .command, .function, .numericPad])
            // Caps Lock changes nothing about these, and the system adds the function flag itself.
            if code == LineKey.erase.code || code == InputController.carrier.code { held.subtract([.capsLock, .function]) }
            flags = held.rawValue
            if case .char(let scalar)? = typed { char = scalar.value } else { char = nil }
        }

        static let erase = LineKey(code: 51)
    }

    /// F20: on no Mac keyboard, and typed by nobody.
    private static let carrier = LineKey(code: 90)

    /// One for the process: a key may come back to another session than the one that posted it.
    private static let line = KeyLine<LineKey>(erase: .erase, carrier: carrier) { key in
        let source = CGEventSource(stateID: .privateState)
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: source, virtualKey: key.code, keyDown: down)
            event?.flags = CGEventFlags(rawValue: UInt64(key.flags))
            event?.post(tap: .cgSessionEventTap)
        }
        watchLine()
    }

    /// Posted keys come back within a few milliseconds. Nothing must wait for one that does not.
    private static func watchLine() {
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(500)) { [steps = line.steps] in
            guard !line.idle else { return }
            // Keys typed meanwhile count as steps too: with this look gone, a lost key would hold them for good.
            guard line.steps == steps else { return watchLine() }
            Logger(subsystem: "io.github.ngosen.inputmethod", category: "session").notice("line: stalled")
            line.giveUp()
        }
    }

    private static func name(_ answer: KeyLine<LineKey>.Answer) -> String {
        switch answer {
        case .user: return "user"
        case .pass: return "pass"
        case .taken: return "taken"
        case .insert: return "insert"
        }
    }

    /// The word in progress ends as it is shown. Keys that wait were pressed before the switch
    /// and keep their memory; the key after them finds the state changed by itself.
    static func languageChanged() {
        if line.idle { KeyboardSwitches.interrupt() }
    }

    /// What a key that waited does to the text.
    private func step(_ key: LineKey) -> KeyLine<LineKey>.Step {
        if key == .erase {
            mnf_console_erased(console)
            return .replace(erase: 1, text: "")
        }
        guard let char = key.char else {
            mnf_console_forget(console)
            return .send
        }
        if key.english {
            mnf_console_forget(console)
        } else if let edit = edit(char) { return .replace(erase: edit.erase, text: edit.text) }
        return .add(Unicode.Scalar(char).map { String(Character($0)) } ?? "")
    }

    private func edit(_ char: UInt32) -> (erase: Int, text: String)? {
        var out = MnfText()
        guard mnf_word_key(console, char, 0, &out) == MNF_REPLACE else { return nil }
        defer { mnf_edit_free(out.text, out.len) }
        let text = String(utf16CodeUnits: out.text, count: out.len)
        let erase = text.utf16.prefix { $0 == 0x7F }.count
        return (erase, String(text.unicodeScalars.dropFirst(erase)))
    }

    /// Google Docs, with the permission to press keys: the word is the one remembered from the
    /// keys, and its old end is removed with Backspace keys.
    private func typePressed(_ event: NSEvent) -> Bool {
        if clicks != DocsPage.clicks {
            clicks = DocsPage.clicks
            mnf_console_forget(console)
        }
        // Nothing here can be read back: a password signal of any kind stops this path.
        guard !IsSecureEventInputEnabled(), passwordSignal() == 0, mnf_banned(field) == 0, case .char(let scalar)? = typedKey(event) else {
            if event.keyCode == backspace, event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty {
                mnf_console_erased(console)
            } else {
                mnf_console_forget(console)
            }
            return false
        }
        guard let edit = edit(scalar.value) else { return false }
        if shapes { log.notice("line: posts \(edit.erase, privacy: .public)") }
        Self.line.replace(erase: edit.erase, text: edit.text)
        return true
    }

    private var clicks = DocsPage.clicks

    /// Presses Backspace for each erase character and types the rest, as
    /// key events: an erase character sent as text breaks the line at a
    /// shell's prompt in VS Code's terminal, and Warp takes none.
    /// `leaks`: the key that caused the edit is typed all the same and is erased too.
    /// `letters`: a key for each character. Measured: VS Code's terminal takes a key of several as
    /// pasted text and sends it from a timer, after the keys that follow. Such keys do not return.
    private func press(_ text: String, leaks: Bool = false, letters: Bool = false) {
        let source = CGEventSource(stateID: .combinedSessionState)
        func post(_ key: UInt16, _ units: [UniChar] = []) {
            for down in [true, false] {
                let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
                if !units.isEmpty { event?.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units) }
                // Shift may still be held for the user's key. Measured in Alacritty: text pressed
                // with it loses a character.
                event?.flags = []
                event?.setIntegerValueField(.eventSourceUserData, value: Self.ownKeys)
                event?.post(tap: .cgSessionEventTap)
            }
        }
        let units = (leaks ? [0x7F] : []) + Array(text.utf16)
        let rest = units.filter { $0 != 0x7F }
        pressedLife = letters ? 2 : 0.5
        pressedBackspaces += units.count - rest.count
        pressedText = rest.isEmpty || letters ? nil : String(utf16CodeUnits: rest, count: rest.count)
        pressedAt = Date()
        for part in units.split(omittingEmptySubsequences: false, whereSeparator: { $0 == 0x7F }).enumerated() {
            if part.offset > 0 { post(backspace) }
            if letters {
                for letter in String(decoding: part.element, as: UTF16.self).unicodeScalars { post(0, Array(String(letter).utf16)) }
            } else if !part.element.isEmpty {
                post(0, Array(part.element))
            }
        }
    }

    private enum TypedKey {
        case char(Unicode.Scalar)
        case enter
        /// Only where the field may bring back what the last word end changed.
        case backspace
        /// A tap of the lock key.
        case lock
    }

    /// The key as the engine sees it, nil for shortcuts and keys that type nothing.
    private func typedKey(_ event: NSEvent) -> TypedKey? {
        if !event.modifierFlags.intersection([.command, .control, .option]).isEmpty { return nil }
        if returnKeys.contains(event.keyCode) { return .enter }
        guard let scalars = event.characters?.unicodeScalars, scalars.count == 1, let scalar = scalars.first,
            scalar.value >= 0x20, scalar.value != 0x7F,
            // Arrow and function keys arrive as private-use characters.
            !(0xF700...0xF8FF).contains(scalar.value)
        else { return nil }
        return .char(scalar)
    }

    private func type(_ key: TypedKey, shift: Bool = false, in client: IMKTextInput) -> Bool {
        var place = LinesBox.Place.none
        if case .char(" ") = key { place = LinesBox.place(in: NSWorkspace.shared.frontmostApplication, for: client.bundleIdentifier()) }
        // Before the questions below, which take a busy application long enough for the next key.
        let holds = place.tail != nil && mnf_template_due(field) != 0 && HeldKeys.start()
        var expanded = false
        defer { if holds, !expanded { HeldKeys.release() } }
        let selection = client.selectedRange()
        let hasCaret = selection.location != NSNotFound
        let caret = hasCaret ? selection.location : 0
        let before = hasCaret ? textBefore(caret, units: Int(MNF_READ_UTF16), in: client) : nil
        noteUnreadable(hasCaret && before == nil, caret: caret, in: client)
        let asked = hasCaret && !Self.nothingAfter.contains(client.bundleIdentifier() ?? "")
        let after: (state: UInt8, value: UInt32) = asked ? charAfter(caret, in: client) : (0, 0)
        let access = TSMDocumentPropertyTag(kTSMDocumentSupportDocumentAccessPropertyTag)
        if shapes {
            // Numbers about the field, never its text.
            var actual = NSRange(location: NSNotFound, length: 0)
            let tail = client.string(from: NSRange(location: caret, length: 2), actualRange: &actual)
            // What kind of characters surround the caret, not which ones.
            log.notice("kinds: before \(Self.kinds(before), privacy: .public) after \(Self.kinds(tail), privacy: .public)")
            var single = NSRange(location: NSNotFound, length: 0)
            let one = client.string(from: NSRange(location: caret, length: 1), actualRange: &single)
            var whole = NSRange(location: NSNotFound, length: 0)
            let all = client.string(from: NSRange(location: 0, length: 4096), actualRange: &whole)
            log.notice(
                "field: caret \(hasCaret ? caret : -1, privacy: .public) selected \(selection.length, privacy: .public) length \(client.length(), privacy: .public) before \(before?.utf16.count ?? -1, privacy: .public) after \(tail?.utf16.count ?? -1, privacy: .public) at \(actual.location == NSNotFound ? -1 : actual.location, privacy: .public)+\(actual.length, privacy: .public) one \(one?.utf16.count ?? -1, privacy: .public) at \(single.location == NSNotFound ? -1 : single.location, privacy: .public)+\(single.length, privacy: .public) whole \(all?.utf16.count ?? -1, privacy: .public) at \(whole.location == NSNotFound ? -1 : whole.location, privacy: .public)+\(whole.length, privacy: .public)"
            )
        }

        #if FAULTS
            // The session ban lifts as soon as Secure Input is off again.
            if mnf_refusal(field) == 1, !IsSecureEventInputEnabled(), faulted("ban-lifts") { mnf_activated(field) }
            let blind = IsSecureEventInputEnabled() && faulted("no-password")
            // A selection is reported as none: text is edited next to it.
            let unselected = hasCaret && selection.length > 0 && faulted("ignore-selection")
        #else
            let blind = false
            let unselected = false
        #endif
        // A terminal read in place is asked about hidden prompts as well:
        // a local prompt turns echo off before any other signal shows.
        let terminal = Self.terminals.contains(client.bundleIdentifier() ?? "")
        let hidden: UInt8 =
            terminal ? mnf_app_hides_input(NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0) : 0
        var edit = MnfEdit()
        let (kind, value): (UInt8, UInt32) =
            switch key {
            case .char(let scalar): (UInt8(MNF_KEY_CHAR), scalar.value)
            case .enter: (UInt8(MNF_KEY_ENTER), 0)
            case .backspace: (UInt8(MNF_KEY_BACKSPACE), 0)
            case .lock: (UInt8(MNF_KEY_LOCK), 0)
            }
        let front = NSWorkspace.shared.frontmostApplication
        let browser = Self.chromium.contains(client.bundleIdentifier() ?? "") && front?.bundleIdentifier == client.bundleIdentifier()
        let named = browser && Self.barNamesNothing.contains(client.bundleIdentifier() ?? "")
        let bar = browser && (named ? !Self.isPage(client) : AddressBar.known(for: front?.processIdentifier ?? 0))
        var inWord = false
        let verdict = withUnits(before) { units, count in
            var reading = MnfReading(
                secure_input: IsSecureEventInputEnabled() && !blind ? 1 : 0,
                password: blind ? 0 : passwordSignal(),
                document_access: client.supportsProperty(access) ? 1 : 0,
                has_selection: hasCaret ? 1 : 0,
                caret: UInt64(caret),
                selection_len: UInt64(hasCaret && !unselected ? selection.length : 0),
                before: units,
                before_len: count,
                after_state: after.state,
                after: after.value,
                distrusted: Self.distrusted.contains(client.bundleIdentifier() ?? "") ? 1 : 0,
                terminal: terminal ? 1 : 0,
                hidden_input: hidden,
                browser: electron || Self.browsers.contains(client.bundleIdentifier() ?? "") ? 1 : 0,
                lagging: electron || Self.lagging.contains(client.bundleIdentifier() ?? "") ? 1 : 0,
                idle: idle ? 1 : 0,
                keeps_old_answer: Self.keepsOldAnswer.contains(client.bundleIdentifier() ?? "") ? 1 : 0,
                address_bar: bar ? 1 : 0,
                shift: shift ? 1 : 0)
            if place.takesLines, writeTemplate(at: caret, &reading, tail: place.tail, holds: holds, in: client) {
                (inWord, expanded) = (true, true)
                return MNF_REPLACE
            }
            if case .char(let scalar) = key {
                let clicked = clicksTyped != DocsPage.clicks
                clicksTyped = DocsPage.clicks
                if hasCaret, selection.length == 0, after.state == 2, let next = Unicode.Scalar(after.value), next.properties.isAlphabetic,
                    changeInWord(scalar, at: caret, &reading, clicked: clicked, in: client)
                {
                    inWord = true
                    return MNF_REPLACE
                }
            }
            return mnf_key(field, kind, value, &reading, &edit)
        }
        if inWord { return true }
        // A key that met a selection: a suggestion, if this is the address bar.
        if browser, !named, hasCaret, selection.length > 0, let pid = front?.processIdentifier { AddressBar.ask(pid) }
        if shapes, browser { log.notice("bar: \(bar ? 1 : 0, privacy: .public)") }
        noteRefusal(in: client)
        if shapes {
            // Counts and yes/no answers only, behind a switch that is off by default.
            log.notice(
                "shape: caret \(hasCaret ? caret : -1, privacy: .public) selected \(selection.length, privacy: .public) before \(before?.utf16.count ?? -1, privacy: .public) after \(after.state, privacy: .public) word \(Self.trailingLetters(before), privacy: .public) last \(Self.lastClass(before), privacy: .public) access \(client.supportsProperty(access), privacy: .public) length \(client.length(), privacy: .public) verdict \(verdict, privacy: .public)"
            )
        }
        #if FAULTS
            if verdict != MNF_REPLACE, case .char = key {
                passed += 1
                // Every fourth key that should pass is swallowed.
                if passed % 4 == 0, faulted("swallow-key") { return true }
            }
        #endif
        guard verdict == MNF_REPLACE else { return false }
        defer { mnf_edit_free(edit.insert, edit.insert_len) }

        let insert = String(utf16CodeUnits: edit.insert, count: edit.insert_len)
        // Built on an edit the application has yet to report, the range can
        // reach before the start of what it reports: not expressible.
        guard Int(edit.delete_utf16) <= caret else {
            mnf_moved(field)
            return false
        }
        client.insertText(insert, replacementRange: NSRange(location: caret - edit.delete_utf16, length: edit.delete_utf16 + edit.delete_after_utf16))

        // insertText returns nothing: reading back is the only way to know.
        let now = client.selectedRange()
        let nowHasCaret = now.location != NSNotFound
        let back = nowHasCaret ? textBefore(now.location, units: edit.read_back_utf16, in: client) : nil
        let written = withUnits(back) { units, count in
            mnf_written(field, units, count, nowHasCaret ? 1 : 0, UInt64(nowHasCaret ? now.location : 0))
        }
        if written == 0 { log.notice("edit not confirmed, session banned") }
        if written == 2 {
            // The text is as it was: some applications show an edit a moment later.
            // Looked for early: a page may empty its field soon after, which is not a lost edit.
            awaitEdit(mnf_edit_serial(field), units: edit.read_back_utf16, in: client, looks: [5, 20, 60, 200, 500, 1000, Int(MNF_SETTLE_MS)], since: .now())
        }
        if shapes {
            let wantCaret = caret - edit.delete_utf16 + edit.insert_len
            log.notice(
                "shape after edit: delete \(edit.delete_utf16, privacy: .public) insert \(edit.insert_len, privacy: .public) caret \(nowHasCaret ? now.location : -1, privacy: .public) want \(wantCaret, privacy: .public) read \(back?.utf16.count ?? -1, privacy: .public) want \(edit.read_back_utf16, privacy: .public) unchanged \(back == before, privacy: .public) confirmed \(written, privacy: .public)"
            )
        }
        if shapes, written == 2, let before {
            // How long the application takes to show an edit it applies late.
            let expected = String(utf16CodeUnits: Array(before.utf16.dropLast(edit.delete_utf16)), count: before.utf16.count - edit.delete_utf16) + insert
            let want = edit.read_back_utf16
            for delay in [5, 20, 60, 200] {
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(delay)) { [weak self] in
                    guard let self else { return }
                    let at = client.selectedRange()
                    let late = at.location == NSNotFound ? nil : self.textBefore(at.location, units: want, in: client)
                    log.notice("late read after \(delay, privacy: .public) ms: as expected \(late == expected, privacy: .public)")
                }
            }
        }
        #if FAULTS
            // The key is typed again after the edit.
            if faulted("double-key") { return false }
        #endif
        // An edit that cannot be confirmed may still land late: the key is not typed again.
        return edit.pass_key == 0
    }

    /// Reads back a late edit at each of `looks`, in milliseconds, until it shows. The last one judges it.
    private func awaitEdit(_ serial: UInt64, units: Int, in client: IMKTextInput, looks: [Int], since start: DispatchTime) {
        guard let next = looks.first else { return }
        DispatchQueue.main.asyncAfter(deadline: start + .milliseconds(next)) { [weak self] in
            guard let self else { return }
            let last = looks.count == 1
            let at = client.selectedRange()
            let has = at.location != NSNotFound
            let late = has ? self.textBefore(at.location, units: units, in: client) : nil
            let shown = self.withUnits(late) { text, count in
                (last ? mnf_settle : mnf_peek)(self.field, serial, text, count, has ? 1 : 0, UInt64(has ? at.location : 0))
            }
            if shown == 1 {
                // Tells a slow machine from a broken field in a log sent with a report.
                if next >= 200 { log.notice("late edit: settled after \(next, privacy: .public) ms") }
                return
            }
            if last {
                log.notice("late edit never showed, session banned")
            } else {
                self.awaitEdit(serial, units: units, in: client, looks: Array(looks.dropFirst()), since: start)
            }
        }
    }

    /// One letter per character: l letter, d digit, s space, n line end,
    /// z zero width, b no-break space, o anything else.
    private static func kinds(_ text: String?) -> String {
        guard let text else { return "none" }
        return String(
            text.unicodeScalars.suffix(4).map { scalar -> Character in
                switch scalar.value {
                case 0x20: return "s"
                case 0x0A, 0x0D, 0x2028, 0x2029: return "n"
                case 0x200B, 0x200C, 0x200D, 0xFEFF, 0x2060: return "z"
                case 0xA0: return "b"
                default: return scalar.properties.isAlphabetic ? "l" : (scalar.properties.numericType != nil ? "d" : "o")
                }
            })
    }

    /// The text ending at `caret`, nil when the field does not return exactly that.
    private func textBefore(_ caret: Int, units: Int, in client: IMKTextInput) -> String? {
        let start = max(0, caret - units)
        if start == caret { return "" }
        var actual = NSRange(location: NSNotFound, length: 0)
        guard let text = client.string(from: NSRange(location: start, length: caret - start), actualRange: &actual),
            actual.location != NSNotFound, actual.location + actual.length == caret,
            text.utf16.count == actual.length
        else { return nil }
        return text
    }

    /// Clicks up to the last key typed into a field that is read.
    private var clicksTyped = DocsPage.clicks

    /// Measured. No browser: a page's code editor (Monaco) takes the change of the text after the
    /// caret for typed text, and nothing tells it from an ordinary box.
    private static let marksInWord: Set<String> = ["com.apple.TextEdit", "com.apple.Notes"]

    /// A tone key typed inside a word (`nh|anh` and `s`): the word changed around the caret, which
    /// stays where it is. True when the key was used up.
    private func changeInWord(_ key: Unicode.Scalar, at caret: Int, _ reading: inout MnfReading, clicked: Bool, in client: IMKTextInput) -> Bool {
        guard Self.marksInWord.contains(client.bundleIdentifier() ?? "") else { return false }
        let after = Array(wordAfter(caret, in: client).utf16)
        var edit = MnfInWord()
        guard mnf_in_word(field, key.value, &reading, after, after.count, clicked ? 1 : 0, &edit) == MNF_REPLACE else { return false }
        defer {
            mnf_edit_free(edit.before.text, edit.before.len)
            mnf_edit_free(edit.after.text, edit.after.len)
        }
        let head = String(utf16CodeUnits: edit.before.text, count: edit.before.len)
        let tail = String(utf16CodeUnits: edit.after.text, count: edit.after.len)
        let start = caret - edit.before_utf16
        guard start >= 0 else { return false }
        // The caret stays at the end of the first edit, but goes with marked text.
        client.insertText(tail, replacementRange: NSRange(location: start, length: edit.before_utf16 + edit.after_utf16))
        client.setMarkedText(
            head, selectionRange: NSRange(location: head.utf16.count, length: 0), replacementRange: NSRange(location: start, length: 0))
        client.insertText(head, replacementRange: NSRange(location: NSNotFound, length: 0))
        log.notice("tone in mid-word")
        return true
    }

    /// A Space after the abbreviation of a template: its lines are written, the space after them.
    /// `tail`: how many characters stand after the caret where the caret has to be brought behind the
    /// text with pressed keys. True when the key was used up.
    private func writeTemplate(at caret: Int, _ reading: inout MnfReading, tail: Int?, holds: Bool, in client: IMKTextInput) -> Bool {
        // Without that, keys typed meanwhile would land in the first line: the abbreviation stays.
        // Asked first, since the field forgets the word once it has given its text.
        if tail != nil, !holds { return false }
        var edit = MnfEdit()
        guard Self.line.idle, mnf_template(field, &reading, &edit) == MNF_REPLACE else { return false }
        defer { mnf_edit_free(edit.insert, edit.insert_len) }
        guard edit.delete_utf16 <= caret else { return false }
        let text = String(utf16CodeUnits: edit.insert, count: edit.insert_len) + " "
        let place = NSRange(location: caret - edit.delete_utf16, length: edit.delete_utf16)
        client.insertText(text, replacementRange: place)
        log.notice("template: written, after the caret \(tail ?? -1, privacy: .public)")
        guard let tail else { return true }
        // Measured in Zalo 26.12.20: the caret stays in the first line. Lines written one by one, with
        // Shift and Return between them, lose text: the box ends the session at each new line.
        let length = text.filter { !$0.isNewline }.utf16.count
        LinesBox.wait(length: length, tail: tail, behind: false) {
            // Command and the arrow down: the end of the text.
            HeldKeys.press([
                (125, [.maskCommand, .maskSecondaryFn, .maskNumericPad], 1), (123, [.maskSecondaryFn, .maskNumericPad], tail),
            ])
            LinesBox.wait(length: length, tail: tail, behind: true) { HeldKeys.release() }
        }
        return true
    }

    /// The text from the caret to the end of the word at least. Asked for more than there is, a
    /// field may answer nothing.
    private func wordAfter(_ caret: Int, in client: IMKTextInput) -> String {
        func read(_ length: Int) -> String? {
            var actual = NSRange(location: NSNotFound, length: 0)
            guard let text = client.string(from: NSRange(location: caret, length: length), actualRange: &actual), actual.location == caret,
                !text.isEmpty
            else { return nil }
            return text
        }
        func ends(_ text: String) -> Bool { text.unicodeScalars.contains { !$0.properties.isAlphabetic } }
        guard var length = [32, 16, 8, 4, 2, 1].first(where: { read($0) != nil }), var text = read(length) else { return "" }
        while !ends(text), length < 32, let more = read(length + 1), more.utf16.count > text.utf16.count {
            length += 1
            text = more
        }
        return text
    }

    private func charAfter(_ caret: Int, in client: IMKTextInput) -> (state: UInt8, value: UInt32) {
        var actual = NSRange(location: NSNotFound, length: 0)
        // One character: a browser gives no answer to a range that runs
        // past the end, also when a character is there.
        if let text = client.string(from: NSRange(location: caret, length: 1), actualRange: &actual),
            actual.location == caret, let scalar = text.unicodeScalars.first
        {
            return (2, scalar.value)
        }
        // Nothing came back: the end of the text only if the field says so.
        return client.length() == caret ? (1, 0) : (0, 0)
    }

    private func withUnits(_ text: String?, _ body: (UnsafePointer<UInt16>?, Int) -> Int32) -> Int32 {
        guard let text else { return body(nil, 0) }
        let units = Array(text.utf16)
        return units.withUnsafeBufferPointer { body($0.baseAddress ?? UnsafePointer(bitPattern: 1), units.count) }
    }
}

    /// 1 when the application in front holds Secure Input, 0 when nobody or
    /// another process does, 2 when the holder cannot be told.
func passwordSignal() -> UInt8 {
        guard IsSecureEventInputEnabled() else { return 0 }
        guard let session = CGSessionCopyCurrentDictionary() as? [String: Any],
            let holder = session["kCGSSessionSecureInputPID"] as? Int,
            let front = NSWorkspace.shared.frontmostApplication?.processIdentifier
        else { return 2 }
        return holder == Int(front) ? 1 : 0
    }

/// Watches for password prompts whether or not a session is active.
final class PasswordWatch {
    static let shared = PasswordWatch()
    private let memory = mnf_memory_new()
    private var timer: Timer?

    func start() {
        timer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in self?.look() }
    }

    /// The application in front, after one more look at it.
    @discardableResult
    func look() -> pid_t {
        let front = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
        mnf_memory_sample(memory, front, passwordSignal())
        return front
    }

    /// Whether the application in front showed a password prompt and has
    /// not been left since.
    func tainted() -> Bool {
        mnf_memory_tainted(memory, look()) == 1
    }
}

/// Counts changes of the selected keyboard, for every session of this
/// process.
enum KeyboardSwitches {
    private(set) static var count = 0
    private static var observer: NSObjectProtocol?
    /// Called at a switch away, by the session that last had a key.
    static var left: (() -> Void)?

    static func watch() {
        guard observer == nil else { return }
        let name = Notification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String)
        observer = DistributedNotificationCenter.default().addObserver(forName: name, object: nil, queue: .main) { _ in
            // Only a switch away counts. Measured: word of the switch back
            // arrives after the first keys typed with this input method, and
            // forgetting then cut the word being typed in two.
            let now = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
            let id = TISGetInputSourceProperty(now, kTISPropertyInputSourceID).map {
                Unmanaged<CFString>.fromOpaque($0).takeUnretainedValue() as String
            }
            if !(id ?? "").hasPrefix(Bundle.main.bundleIdentifier ?? "\u{0}") {
                interrupt()
            }
        }
    }

    /// Whatever is remembered of the text no longer holds, in every session.
    static func interrupt() {
        count += 1
        left?()
    }
}

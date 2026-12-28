import AppKit
import os

/// Holds back what the user types while a template goes into an application that ends its session
/// and moves its caret meanwhile. Measured in Zalo: for some 0.1 s after the text went in, keys
/// reach the box without the input method, at the old caret. So they are stopped before any
/// application gets them, and typed again in their order once the caret stands behind the text.
/// Needs the Accessibility permission, which a template there needs anyway. Nothing is kept or logged.
enum HeldKeys {
    private struct State {
        var holding = false
        var moving = false
        var held: [CGEvent] = []
        /// Keys whose press was held: their release must come after it.
        var pressed: Set<Int64> = []
        /// Posted here and not yet seen by the tap.
        var flying = 0
        var last = Date.distantPast
    }
    private static let lock = NSLock()
    private static var state = State()

    /// Keys that bring the caret behind the text are on their way: they are the application's.
    static var moving: Bool { lock.withLock { state.moving } }

    /// Made once and only switched on and off after that. Main thread only, as all below.
    private static var tap: CFMachPort?
    private static var on = false
    private static var releasing = false
    /// Which hold this is: a timer set for an earlier one must not end it.
    private static var serial = 0
    /// Seen by the tap on what is posted here.
    private static let mark: Int64 = 0x4E67_6F54
    /// Nothing is held longer, whatever the application does.
    private static let longest: TimeInterval = 1.2
    /// Zalo describes its text a key late when keys come closer together.
    private static let apart: TimeInterval = 0.03
    /// An event that is with a tap when it is switched off is lost, and Zalo takes a key whose
    /// release it never saw for still pressed. So the tap goes when nobody has typed for so long.
    private static let quiet: TimeInterval = 0.3

    /// Keys that reached the input method, and how far the keyboard's own count was ahead of that
    /// when nothing was on its way.
    private static var arrived: UInt32 = 0
    private static var ahead: UInt32 = 0

    static func keyArrived() { arrived &+= 1 }

    /// Called now and then: after a pause every key pressed has arrived, or went somewhere else.
    static func compare() {
        guard !lock.withLock({ state.holding }), CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: .keyDown) > 0.6 else { return }
        ahead = pressed() &- arrived
    }

    private static func pressed() -> UInt32 { CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown) }

    /// False when macOS allows no tap, or when another key went down since the one being handled:
    /// that one is with the application already and would land in the text (measured in Zalo while
    /// it is slow). Counted, since a key arrives stamped with the time it was handed over, not pressed.
    static func start() -> Bool {
        guard hold() else { return false }
        let coming = Int32(bitPattern: pressed() &- arrived &- ahead)
        guard coming > 0 else { return true }
        Logger(subsystem: "io.github.ngosen.inputmethod", category: "session").notice("held keys: \(coming, privacy: .public) already on the way")
        release()
        return false
    }

    private static func hold() -> Bool {
        guard !lock.withLock({ state.holding }) else { return false }
        if tap == nil { tap = make() }
        guard let tap else { return false }
        CGEvent.tapEnable(tap: tap, enable: true)
        // The permission may have been taken back.
        guard CGEvent.tapIsEnabled(tap: tap) else { return false }
        serial += 1
        (on, releasing) = (true, false)
        lock.withLock { (state.holding, state.moving, state.flying, state.pressed) = (true, false, 0, []) }
        DispatchQueue.main.asyncAfter(deadline: .now() + longest) { [serial] in
            guard serial == self.serial, !releasing, lock.withLock({ state.holding }) else { return }
            Logger(subsystem: "io.github.ngosen.inputmethod", category: "session").notice("held keys: let go late")
            release()
        }
        return true
    }

    /// The tap has a thread of its own: the main one waits for answers of the application, which
    /// itself may wait for a key.
    private static func make() -> CFMachPort? {
        let mask = CGEventMask(1 << CGEventType.keyDown.rawValue | 1 << CGEventType.keyUp.rawValue)
        guard
            let made = CGEvent.tapCreate(
                tap: .cgSessionEventTap, place: .headInsertEventTap, options: .defaultTap, eventsOfInterest: mask,
                callback: { _, type, event, _ in HeldKeys.met(type, event) ? Unmanaged.passUnretained(event) : nil }, userInfo: nil)
        else { return nil }
        let thread = Thread {
            CFRunLoopAddSource(CFRunLoopGetCurrent(), CFMachPortCreateRunLoopSource(nil, made, 0), .commonModes)
            CFRunLoopRun()
        }
        thread.qualityOfService = .userInteractive
        thread.start()
        return made
    }

    /// Whether the event goes on to the application.
    private static func met(_ type: CGEventType, _ event: CGEvent) -> Bool {
        guard type == .keyDown || type == .keyUp else {
            // Switched off by macOS, for being slow: what is held must still come out in order.
            DispatchQueue.main.async { if on, let tap { CGEvent.tapEnable(tap: tap, enable: true) } }
            return true
        }
        return lock.withLock {
            state.last = Date()
            if event.getIntegerValueField(.eventSourceUserData) == mark {
                state.flying -= 1
                return true
            }
            guard state.holding, let copy = event.copy() else { return true }
            // A key that went down before belongs to the application, and so does its release.
            let code = event.getIntegerValueField(.keyboardEventKeycode)
            if type == .keyDown {
                state.pressed.insert(code)
            } else if state.pressed.remove(code) == nil {
                return true
            }
            state.held.append(copy)
            return false
        }
    }

    /// Pressed while the user's keys wait: each key so often.
    static func press(_ keys: [(code: CGKeyCode, flags: CGEventFlags, times: Int)]) {
        lock.withLock { state.moving = true }
        let source = CGEventSource(stateID: .privateState)
        for key in keys {
            for _ in 0..<key.times {
                for down in [true, false] {
                    guard let event = CGEvent(keyboardEventSource: source, virtualKey: key.code, keyDown: down) else { continue }
                    event.flags = key.flags
                    post(event)
                }
            }
        }
    }

    private static func post(_ event: CGEvent) {
        event.setIntegerValueField(.eventSourceUserData, value: mark)
        event.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        lock.withLock { state.flying += 1 }
        event.post(tap: .cgSessionEventTap)
    }

    /// The caret is where it belongs: the keys held are typed, those that come meanwhile after them.
    static func release() {
        guard !releasing, lock.withLock({ state.holding }) else { return }
        releasing = true
        next(Date())
    }

    private static func next(_ since: Date) {
        // The keys posted last may still be on their way; one lost must not hold the others for good.
        let late = Date().timeIntervalSince(since) > 0.2
        let (event, done) = lock.withLock { () -> (CGEvent?, Bool) in
            if state.flying > 0, !late { return (nil, false) }
            state.moving = false
            guard state.held.isEmpty else { return (state.held.removeFirst(), false) }
            state.holding = false
            return (nil, true)
        }
        if done {
            releasing = false
            return rest(serial)
        }
        if let event { post(event) }
        let pause = event.map { $0.type == .keyDown ? apart : 0 } ?? 0.003
        DispatchQueue.main.asyncAfter(deadline: .now() + pause) { next(event == nil ? since : Date()) }
    }

    private static func rest(_ which: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + quiet) {
            guard which == serial, on, let tap else { return }
            guard lock.withLock({ Date().timeIntervalSince(state.last) >= quiet }) else { return rest(which) }
            on = false
            CGEvent.tapEnable(tap: tap, enable: false)
        }
    }
}

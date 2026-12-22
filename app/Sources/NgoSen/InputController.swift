import InputMethodKit
import os

// Events only: an input method sees passwords, so no key or text is ever logged.
private let log = Logger(subsystem: "io.github.ngosen.inputmethod", category: "session")

@objc(NgoSenInputController)
final class InputController: IMKInputController {
    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        log.notice("session activated")
    }

    override func deactivateServer(_ sender: Any!) {
        log.notice("session deactivated")
        super.deactivateServer(sender)
    }

    // Every key goes back to the application untouched.
    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool { false }
}

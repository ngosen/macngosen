import Cocoa
import InputMethodKit

// The Objective-C name is fixed here because Info.plist names the class
// (InputMethodServerControllerClass) and macOS looks it up at run time.
@objc(NgoSenInputController)
final class InputController: IMKInputController {
    // Every key goes back to the application untouched.
    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        false
    }
}

import Cocoa
import InputMethodKit
import os

// The same executable is the settings window when it runs from the helper bundle.
if Bundle.main.bundleIdentifier?.hasSuffix(SettingsWindow.suffix) == true {
    if CommandLine.arguments.dropFirst().first == UpdateCheck.command { UpdateCheck.run() }
    SettingsWindow.run()
}

guard let bundleID = Bundle.main.bundleIdentifier,
    let connection = Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String
else {
    FileHandle.standardError.write(Data("NgoSen: not running from its application bundle\n".utf8))
    exit(2)
}

// The commands exist for the install scripts and the registration probe.
// Without one, the process serves input sessions.
switch CommandLine.arguments.dropFirst().first {
case "--status":
    printStatus(bundleID: bundleID)
    exit(0)
case "--register":
    let status = register(bundle: Bundle.main)
    // The installer starts this through the user's session and sees no output: the log tells.
    Logger(subsystem: "io.github.ngosen.inputmethod", category: "server").notice("register: \(status, privacy: .public)")
    print("register: \(status)")
    printStatus(bundleID: bundleID)
    exit(status == noErr ? 0 : 1)
case "--enable":
    let results = setEnabled(true, bundleID: bundleID)
    print("enable: \(results)")
    printStatus(bundleID: bundleID)
    exit(!results.isEmpty && results.allSatisfy { $0 == noErr } ? 0 : 1)
case "--disable":
    let results = setEnabled(false, bundleID: bundleID)
    print("disable: \(results)")
    printStatus(bundleID: bundleID)
    exit(results.allSatisfy { $0 == noErr } ? 0 : 1)
case .some(let other):
    FileHandle.standardError.write(Data("NgoSen: unknown command \(other)\n".utf8))
    exit(2)
case .none:
    break
}

// Kept alive for the life of the process: it owns the connection applications talk to.
let server = IMKServer(name: connection, bundleIdentifier: bundleID)
Logger(subsystem: "io.github.ngosen.inputmethod", category: "server")
    .notice("server started: \(server == nil ? "no" : "yes", privacy: .public)")
Settings.refresh(for: "")
PasswordWatch.shared.start()
DocsPage.watch(InputController.browserFamilies)
KeyboardSwitches.watch()
FocusedBox.watch(InputController.boxes)
LanguageSwitch.shared.start()
ElectronApp.watch()
LinesBox.watch()
UpdateCheck.start()
NSApplication.shared.run()

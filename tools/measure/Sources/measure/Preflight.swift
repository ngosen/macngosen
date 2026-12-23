// What must hold on the machine before a run means anything.

import AppKit
import Carbon

/// Other programs that add Vietnamese marks. With one running, a mark in a
/// result cannot be credited to the input method under test.
let otherTools = [
    "com.tuyenmai.openkey": "OpenKey", "com.tuyenmai.evkey": "EVKey", "org.tuyenmai.evkey": "EVKey",
    "com.trankynam.GoTiengViet": "GoTiengViet", "com.khaphan.gonhanh": "GoNhanh", "org.gonhanh.GoNhanh": "GoNhanh",
    "com.xkey.XKey": "XKey", "com.viettelex.VietTelex": "VietTelex", "com.vielotus.inputmethod.VieLotus": "VieLotus",
]

/// Returns a status to exit with, or nil when the run may start.
func preflight(allowOtherTools: Bool) -> Int32? {
    guard AXIsProcessTrusted() else {
        print("STOP: the program hosting this run has no Accessibility permission")
        return 77
    }
    // Typing into a password prompt of someone else's is not a measurement.
    guard !IsSecureEventInputEnabled() else {
        print("STOP: Secure Input is on before the run; a program is waiting for a password")
        return 3
    }
    let running = Set(NSWorkspace.shared.runningApplications.compactMap { $0.bundleIdentifier.flatMap { otherTools[$0] } })
    if !running.isEmpty {
        let names = running.sorted().joined(separator: ", ")
        guard allowOtherTools else {
            print("STOP: \(names) is running; quit it, or pass --allow-other-tools for a run that is not official")
            return 3
        }
        print("NOTE: \(names) is running; this run is not official")
    }
    if !Plain.active, Plain.entries() > 0 {
        print("NOTE: \(Plain.entries()) applications are listed to be typed in without marks")
    }
    return nil
}

import AppKit
import CField
import InputMethodKit

/// Where on its window the caret stands. Neither the caret's rectangle nor the frames of windows
/// need a permission, so this tells a page from the address bar where Accessibility may not be
/// asked. Numbers only, never text.
enum CaretPlace {
    /// Points from the top edge of the window that holds the caret to the top of its line. nil:
    /// the application named no place, or one outside its windows.
    static func below(topOf client: IMKTextInput, in pid: pid_t) -> Double? {
        var line = NSRect.zero
        _ = client.attributes(forCharacterIndex: 0, lineHeightRectangle: &line)
        guard line.height > 0, let screen = NSScreen.screens.first else { return nil }
        // Windows are listed from the top of the first screen, the caret from its bottom.
        let caret = CGPoint(x: line.minX, y: screen.frame.maxY - line.maxY)
        let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
        guard let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else { return nil }
        for window in windows where window[kCGWindowOwnerPID as String] as? pid_t == pid && window[kCGWindowLayer as String] as? Int == 0 {
            guard let frame = (window[kCGWindowBounds as String] as? NSDictionary).flatMap({ CGRect(dictionaryRepresentation: $0) }) else { continue }
            // The frontmost has the focus; the caret must be in it.
            return frame.contains(caret) ? caret.y - frame.minY : nil
        }
        return nil
    }
}

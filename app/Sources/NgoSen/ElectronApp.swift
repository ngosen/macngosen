import AppKit
import CField
import os

private let log = Logger(subsystem: "io.github.ngosen.inputmethod", category: "session")

/// Whether an application the input method has no rule for is built on Electron and typed into by
/// the rules of Chrome.
///
/// The running application is asked, not the one installed: Discord's in /Applications only starts
/// another copy (measured). Searching its files takes a while, so it is done when the application
/// comes to the front, off the main thread; until then it is typed into as any unknown one.
enum ElectronApp {
    /// By path and the date of the bundle, as an update may bring a terminal.
    private static var known: [String: Bool] = [:]
    private static var searching: Set<String> = []
    private static let queue = DispatchQueue(label: "io.github.ngosen.inputmethod.electron", qos: .utility)
    private static var pid: pid_t = 0
    private static var key: String?

    static func watch() {
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
        ) { _ in _ = likeChrome(NSWorkspace.shared.frontmostApplication) }
    }

    static func likeChrome(_ app: NSRunningApplication?) -> Bool {
        guard let app else { return false }
        if app.processIdentifier != pid {
            pid = app.processIdentifier
            key = app.bundleURL.flatMap(look)
        }
        return key.flatMap { known[$0] } ?? false
    }

    /// nil when it is not an Electron application.
    private static func look(_ bundle: URL) -> String? {
        guard mnf_is_electron(bundle.path) != 0 else { return nil }
        let info = bundle.appendingPathComponent("Contents/Info.plist").path
        let date = (try? FileManager.default.attributesOfItem(atPath: info))?[.modificationDate] as? Date
        let key = "\(bundle.path) \(date?.timeIntervalSince1970 ?? 0)"
        guard known[key] == nil, searching.insert(key).inserted else { return key }
        queue.async {
            let start = Date()
            let answer = mnf_types_like_chrome(bundle.path) != 0
            DispatchQueue.main.async {
                known[key] = answer
                searching.remove(key)
                log.notice(
                    "electron: like Chrome \(answer ? 1 : 0, privacy: .public) after \(Int(Date().timeIntervalSince(start) * 1000), privacy: .public) ms in \(Bundle(url: bundle)?.bundleIdentifier ?? "?", privacy: .public)"
                )
            }
        }
        return key
    }
}

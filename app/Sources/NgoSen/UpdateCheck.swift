import CField
import Foundation
import os

/// Whether a newer Ngó Sen is out. The input method itself never uses the network: once a day it
/// starts the settings program with `command`, which asks GitHub, stores the answer and ends
/// without a window.
enum UpdateCheck {
    static let key = "UpdateCheck"
    /// The newest version seen, and when the last answer came. The Mac's own, in no backup.
    static let latestKey = "UpdateLatest"
    static let askedKey = "UpdateAsked"
    static let command = "--check-update"
    private static let log = Logger(subsystem: "io.github.ngosen.inputmethod", category: "update")

    static var on: Bool { Stored.meaning(key) == "1" }

    private static var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    /// The version to offer, nil when there is none newer than this one.
    static var offered: String? {
        guard on, let latest = Stored.text(latestKey), let raw = mnf_update_offered(latest, version) else { return nil }
        defer { mnf_string_free(raw) }
        return String(cString: raw)
    }

    static func page(of version: String) -> URL? {
        guard let raw = mnf_update_page(version) else { return nil }
        defer { mnf_string_free(raw) }
        return URL(string: String(cString: raw))
    }

    static func forget() {
        Stored.defaults.removeObject(forKey: latestKey)
        Stored.defaults.removeObject(forKey: askedKey)
    }

    // MARK: In the input method

    private static var timer: Timer?
    private static var asking: Process?

    /// Looks every hour whether a day has passed; the first time soon after the start.
    static func start() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 60) { ask() }
        timer = Timer.scheduledTimer(withTimeInterval: 3600, repeats: true) { _ in ask() }
        timer?.tolerance = 300
    }

    private static func ask() {
        let last = max(0, Stored.defaults.integer(forKey: askedKey))
        guard on, asking == nil, mnf_update_due(UInt64(Date().timeIntervalSince1970), UInt64(last)) == 1 else { return }
        let program = Process()
        program.executableURL = Bundle.main.bundleURL
            .appendingPathComponent("Contents/Helpers/NgoSenSettings.app/Contents/MacOS/NgoSenSettings")
        program.arguments = [command]
        program.standardOutput = FileHandle.nullDevice
        program.standardError = FileHandle.nullDevice
        program.terminationHandler = { ended in
            log.notice("asked for a new version: \(ended.terminationStatus, privacy: .public)")
            DispatchQueue.main.async { asking = nil }
        }
        do { try program.run() } catch { return log.notice("cannot ask for a new version") }
        asking = program
    }

    // MARK: In the settings program

    /// Asks once and ends: 0 answered, 1 no answer, 2 an answer that is no list of releases.
    static func run() -> Never {
        guard on, let address = URL(string: String(cString: mnf_update_list())) else { exit(0) }
        let how = URLSessionConfiguration.ephemeral
        how.timeoutIntervalForRequest = 20
        how.timeoutIntervalForResource = 30
        // Without it the system names this program and its version.
        how.httpAdditionalHeaders = ["User-Agent": "NgoSen", "Accept": "application/vnd.github+json"]
        URLSession(configuration: how).dataTask(with: address) { data, answer, _ in
            guard let answer = answer as? HTTPURLResponse else { exit(1) }
            // Switched off while it asked: nothing is kept.
            Stored.defaults.synchronize()
            guard on else { exit(0) }
            // Any answer counts, also a refusal: asked again tomorrow.
            Stored.defaults.set(Int(Date().timeIntervalSince1970), forKey: askedKey)
            guard answer.statusCode == 200, let data, let raw = mnf_update_newest(String(decoding: data, as: UTF8.self)) else {
                finish(2)
            }
            let newest = String(cString: raw)
            mnf_string_free(raw)
            // A release withdrawn is offered no longer.
            if newest.isEmpty { Stored.defaults.removeObject(forKey: latestKey) } else { Stored.defaults.set(newest, forKey: latestKey) }
            finish(0)
        }.resume()
        DispatchQueue.main.asyncAfter(deadline: .now() + 40) { exit(1) }
        dispatchMain()
    }

    private static func finish(_ status: Int32) -> Never {
        Stored.defaults.synchronize()
        exit(status)
    }
}

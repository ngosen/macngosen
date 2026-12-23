import AppKit
import ApplicationServices
import Carbon
import Foundation
import Network

// `measure omnibox <bundle> marks|abc`: types into the address bar of a
// Chromium browser and reports what happened. Nothing is judged: this
// measures what the input method does there today.
//
// The browser is a second instance with a profile of its own, made for the
// run and removed after it. All of its traffic goes to a proxy inside this
// tool: two made-up hosts are answered, everything else is refused, so no
// word typed here leaves the machine and Return is safe to press.

private let startHost = "zz.example"
private let seedHost = "tieng.example"
// Only this page has a password field: a password seen bans the application.
private let secretHost = "mk.example"

/// Answers the two hosts of the run and refuses the rest.
private final class Proxy: @unchecked Sendable {
    let mark: String
    private var listener: NWListener!
    private let lock = NSLock()
    private var refusals = 0
    private(set) var port: UInt16 = 0

    init(mark: String) { self.mark = mark }

    var refused: Int {
        lock.lock()
        defer { lock.unlock() }
        return refusals
    }

    func start() throws {
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: parameters)
        listener.newConnectionHandler = { [weak self] connection in
            connection.start(queue: .global())
            self?.read(connection, Data())
        }
        let ready = DispatchSemaphore(value: 0)
        listener.stateUpdateHandler = { state in if case .ready = state { ready.signal() } }
        listener.start(queue: .global())
        guard ready.wait(timeout: .now() + 5) == .success, let port = listener.port?.rawValue else { throw Failure("the proxy did not start") }
        self.port = port
    }

    func stop() { listener?.cancel() }

    private func read(_ connection: NWConnection, _ buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65536) { [weak self] data, _, done, error in
            guard let self, error == nil else { return connection.cancel() }
            var buffer = buffer
            if let data { buffer.append(data) }
            guard buffer.count < 65536 else { return connection.cancel() }
            if buffer.range(of: Data("\r\n\r\n".utf8)) != nil {
                connection.send(content: self.respond(buffer), completion: .contentProcessed { _ in connection.cancel() })
            } else if done {
                connection.cancel()
            } else {
                self.read(connection, buffer)
            }
        }
    }

    private func respond(_ data: Data) -> Data {
        let first = String(data: data.prefix(2048), encoding: .utf8)?.components(separatedBy: "\r\n").first ?? ""
        let request = first.split(separator: " ").map(String.init)
        let pages = ["http://\(startHost)/", "http://\(seedHost)/", "http://\(secretHost)/"]
        // Asked for directly, not through the proxy: the page for a browser
        // that keeps its own profile.
        if request.count >= 2, request[0] == "GET", request[1] == "/\(mark)/" {
            return reply(200, "<!doctype html><meta charset=\"utf-8\"><title>\(mark)</title>")
        }
        if request.count >= 2, request[0] == "GET", pages.contains(request[1]) {
            // The password field takes the focus when its page loads.
            let secret = request[1].contains(secretHost) ? "<input type=\"password\" autocomplete=\"new-password\" autofocus size=\"40\">" : ""
            return reply(200, "<!doctype html><meta charset=\"utf-8\"><title>\(mark)</title>\(secret)")
        }
        lock.lock()
        refusals += 1
        lock.unlock()
        return reply(403, "")
    }

    private func reply(_ code: Int, _ body: String) -> Data {
        let bytes = Data(body.utf8)
        var data = Data(
            "HTTP/1.1 \(code) X\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: \(bytes.count)\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
                .utf8)
        data.append(bytes)
        return data
    }
}

private func barAttribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

private func barField(_ element: AXUIElement) -> (text: String, selected: NSRange)? {
    guard barAttribute(element, kAXRoleAttribute) as? String == kAXTextFieldRole, let text = barAttribute(element, kAXValueAttribute) as? String else {
        return nil
    }
    var range = CFRange(location: text.utf16.count, length: 0)
    if let value = barAttribute(element, kAXSelectedTextRangeAttribute), CFGetTypeID(value) == AXValueGetTypeID() {
        AXValueGetValue(value as! AXValue, .cfRange, &range)
    }
    return (text, NSRange(location: range.location, length: range.length))
}

/// The address bar while it holds the keyboard.
private func focusedBar(_ pid: pid_t) -> (text: String, selected: NSRange)? {
    guard let element = barAttribute(AXUIElementCreateApplication(pid), kAXFocusedUIElementAttribute), CFGetTypeID(element) == AXUIElementGetTypeID()
    else { return nil }
    return barField(element as! AXUIElement)
}

/// The address bar wherever the keyboard is: the first text field of the
/// window that is not part of the page.
private func anyBar(_ pid: pid_t) -> String? {
    guard let window = barAttribute(AXUIElementCreateApplication(pid), kAXFocusedWindowAttribute), CFGetTypeID(window) == AXUIElementGetTypeID()
    else { return nil }
    var queue: [(AXUIElement, Int)] = [(window as! AXUIElement, 0)]
    var seen = 0
    while !queue.isEmpty, seen < 2000 {
        let (element, depth) = queue.removeFirst()
        seen += 1
        if barAttribute(element, kAXRoleAttribute) as? String == "AXWebArea" { continue }
        if let found = barField(element) { return found.text }
        guard depth < 12, let children = barAttribute(element, kAXChildrenAttribute) as? [AXUIElement] else { continue }
        queue.append(contentsOf: children.map { ($0, depth + 1) })
    }
    return nil
}

private struct Window {
    let name: String
    let from: Date
    var to = Date()
}

/// Number-only lines of the input method's log, counted for each case.
private func counts(_ windows: [Window]) -> [String: String] {
    guard let first = windows.first else { return [:] }
    let format = DateFormatter()
    format.dateFormat = "yyyy-MM-dd HH:mm:ss"
    let show = Process()
    let pipe = Pipe()
    show.executableURL = URL(fileURLWithPath: "/usr/bin/log")
    show.arguments = [
        "show", "--start", format.string(from: first.from.addingTimeInterval(-1)), "--style", "compact", "--predicate",
        "subsystem == \"io.github.ngosen.inputmethod\"",
    ]
    show.standardOutput = pipe
    show.standardError = FileHandle.nullDevice
    guard (try? show.run()) != nil else { return [:] }
    let text = String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
    show.waitUntilExit()
    let stamp = DateFormatter()
    stamp.dateFormat = "yyyy-MM-dd HH:mm:ss.SSS"
    var result: [String: String] = [:]
    for window in windows {
        var keys = 0
        var selected = 0
        var composed = 0
        var edits = 0
        var refusals: [String] = []
        for line in text.split(separator: "\n") {
            guard line.count > 23, let at = stamp.date(from: String(line.prefix(23))), at >= window.from, at <= window.to else { continue }
            if let range = line.range(of: "field: caret ") {
                keys += 1
                let words = line[range.upperBound...].split(separator: " ")
                if words.count > 2, words[1] == "selected", let length = Int(words[2]), length > 0 { selected += 1 }
            }
            if let range = line.range(of: "stand-in: look "), let look = Int(line[range.upperBound...].prefix(1)), look > 0 { composed += 1 }
            if line.contains("edit: ") || line.contains("late read") { edits += 1 }
            if let range = line.range(of: "refusal: ") { refusals.append(String(line[range.upperBound...].components(separatedBy: " in ")[0])) }
        }
        result[window.name] =
            "keys read in place \(keys), with a selection \(selected), composed \(composed), refusals [\(refusals.joined(separator: ", "))]"
    }
    return result
}

/// Safari cannot be given a profile of its own: the address bar is the
/// user's, with their history behind it. Nothing read from it is printed,
/// only which of this tool's own spellings it holds and how long the rest
/// is; Return is never pressed.
private func runSafariBar(marks: Bool) -> Int32 {
    let bundle = "com.apple.Safari"
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    let before = currentSource()
    let mark = "mn" + UUID().uuidString.prefix(8).lowercased()
    let server = Proxy(mark: mark)
    let domain = inputMethod as CFString
    let shapes = CFPreferencesCopyAppValue("DebugShapes" as CFString, domain)
    let tidy = Tidy(bundle: bundle)
    let target = Target(owner: .bundle(bundle), mark: mark)
    var status: Int32 = 0
    var opened = false
    var windows: [Window] = []
    var lines: [(String, String)] = []
    do {
        try server.start()
        if marks {
            CFPreferencesSetAppValue("DebugShapes" as CFString, kCFBooleanTrue, domain)
            CFPreferencesAppSynchronize(domain)
        }
        try select(marks ? inputMethod : "com.apple.keylayout.ABC")
        try run("/usr/bin/open", ["-b", bundle, "http://127.0.0.1:\(server.port)/\(mark)/"])
        opened = true
        var ready = false
        for _ in 0..<100 where !ready {
            usleep(200_000)
            ready = (try? target.check()) != nil
        }
        guard ready else { throw Failure("the page of this run did not come to the front") }
        sleep(2)
        guard let pid = focusedApplication()?.pid else { throw Failure("the application with focus cannot be told") }
        let cases = [
            ("sentence", "tieengs vieetj", "tiếng việt"), ("sentence again", "tieengs vieetj", "tiếng việt"), ("english", "issue", "issue"),
        ]
        for (name, keys, marked) in cases {
            try target.key(37, command: true)
            usleep(300_000)
            try target.key(backspace)
            usleep(300_000)
            var window = Window(name: name, from: Date())
            try target.line(keys)
            usleep(700_000)
            window.to = Date()
            windows.append(window)
            guard let bar = focusedBar(pid) else {
                lines.append((name, "the address bar could not be read"))
                continue
            }
            let units = Array(bar.text.utf16)
            let suggested = bar.selected.length > 0 && bar.selected.location + bar.selected.length == units.count
            let typed = suggested ? String(utf16CodeUnits: Array(units[..<bar.selected.location]), count: bar.selected.location) : bar.text
            // Only this tool's own spellings are ever printed.
            let first = keys.split(separator: " ")[0]
            let known = [keys, marked, keys.replacingOccurrences(of: "vieetj", with: "việt"), String(first)]
            let shown = known.contains(typed) ? "typed [\(typed)]" : "typed something else, \(typed.utf16.count) characters"
            lines.append((name, "\(shown) suggestion \(suggested ? bar.selected.length : 0)"))
        }
        // Leave the bar as it was found.
        try target.key(escape)
        try target.key(escape)
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    if opened, (try? target.check()) != nil { try? press(13, command: true) }
    usleep(300_000)
    server.stop()
    tidy.finish()
    if marks {
        CFPreferencesSetAppValue("DebugShapes" as CFString, shapes, domain)
        CFPreferencesAppSynchronize(domain)
    }
    if let previous = source(before) { TISSelectInputSource(previous) }
    let seen = marks ? counts(windows) : [:]
    for (name, line) in lines { print("address bar \(name): \(line)\(seen[name].map { " | " + $0 } ?? "")") }
    return status
}

func runOmnibox(bundle: String, marks: Bool) -> Int32 {
    if bundle == "com.apple.Safari" { return runSafariBar(marks: marks) }
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    guard let application = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundle) else {
        print("STOP: \(bundle) is not installed")
        return 3
    }
    let before = currentSource()
    let mark = "mn" + UUID().uuidString.prefix(8).lowercased()
    let profile = FileManager.default.temporaryDirectory.appendingPathComponent("measure-\(UUID().uuidString)")
    let proxy = Proxy(mark: mark)
    let domain = inputMethod as CFString
    let shapes = CFPreferencesCopyAppValue("DebugShapes" as CFString, domain)
    var status: Int32 = 0
    var browser: NSRunningApplication?
    var windows: [Window] = []
    var lines: [(String, String)] = []
    let own = marks ? inputMethod : "com.apple.keylayout.ABC"

    do {
        try proxy.start()
        try FileManager.default.createDirectory(at: profile, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        if marks {
            CFPreferencesSetAppValue("DebugShapes" as CFString, kCFBooleanTrue, domain)
            CFPreferencesAppSynchronize(domain)
        }
        try select("com.apple.keylayout.ABC")
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.createsNewApplicationInstance = true
        configuration.arguments = [
            "--user-data-dir=\(profile.path)", "--proxy-server=http://127.0.0.1:\(proxy.port)", "--no-first-run", "--no-default-browser-check",
            "--disable-search-engine-choice-screen", "--disable-sync", "--disable-component-update", "--disable-background-networking",
            "--use-mock-keychain", "--new-window", "http://\(startHost)/",
        ]
        let launched = DispatchSemaphore(value: 0)
        NSWorkspace.shared.openApplication(at: application, configuration: configuration) { running, _ in
            browser = running
            launched.signal()
        }
        guard launched.wait(timeout: .now() + 30) == .success, let browser else { throw Failure("the browser did not start") }
        let pid = browser.processIdentifier
        let target = Target(owner: .process(pid), mark: mark)
        var ready = false
        for _ in 0..<100 where !ready {
            usleep(200_000)
            ready = (try? target.check()) != nil
        }
        guard ready else { throw Failure("the browser window did not come to the front with the page of this run") }
        sleep(2)

        /// Measured: with the address bar in front a selection does not
        /// always take at once.
        func choose(_ id: String) throws {
            for _ in 0..<4 where (try? select(id)) == nil { usleep(500_000) }
            try select(id)
        }

        /// Empties the address bar, types, and reports what it holds.
        func observe(_ lane: String, _ name: String, _ steps: () throws -> Void) throws {
            try target.key(37, command: true)
            usleep(300_000)
            try target.key(backspace)
            usleep(300_000)
            var window = Window(name: "\(lane) \(name)", from: Date())
            try steps()
            usleep(700_000)
            window.to = Date()
            windows.append(window)
            guard let bar = focusedBar(pid) else {
                lines.append((window.name, "the address bar could not be read"))
                return
            }
            let units = Array(bar.text.utf16)
            let end = bar.selected.location + bar.selected.length
            // A suggestion is the selected rest of the text.
            let suggested = bar.selected.length > 0 && end == units.count
            let typed = suggested ? String(utf16CodeUnits: Array(units[..<bar.selected.location]), count: bar.selected.location) : bar.text
            lines.append((window.name, "typed [\(typed)] suggestion \(suggested ? bar.selected.length : 0)"))
        }

        /// A visit typed by hand is what makes the browser suggest the address.
        func visit(_ host: String, with keyboard: String? = nil) throws {
            try choose("com.apple.keylayout.ABC")
            try target.key(37, command: true)
            usleep(300_000)
            try target.key(backspace)
            try target.line("\(host)/")
            // A keyboard cannot be chosen once a password field has the focus.
            if let keyboard { try choose(keyboard) }
            try target.key(enter)
            sleep(2)
            try target.check()
        }

        try choose(own)
        try observe("no history", "sentence") { try target.line("tieengs vieetj") }
        // The first run of keys after a keyboard is chosen from outside may
        // not be the input method's: the same again tells the two apart.
        try observe("no history", "sentence again") { try target.line("tieengs vieetj") }
        try observe("no history", "english") { try target.line("issue") }

        try visit(seedHost)
        try visit(seedHost)
        try choose(own)
        try observe("history", "sentence") { try target.line("tieengs vieetj") }
        try observe("history", "backspace on a suggestion") {
            try target.line("tie")
            usleep(400_000)
            try target.key(backspace)
        }
        try observe("history", "word after a suggestion") { try target.line("tie vieetj") }

        // The page puts the focus in its password field.
        try visit(secretHost, with: own)
        try target.line("banj as")
        usleep(400_000)
        try observe("history", "after a password field") { try target.line("vieetj") }

        // Last: the page that follows is not this run's and takes no more keys.
        try target.key(37, command: true)
        usleep(300_000)
        try target.key(backspace)
        usleep(300_000)
        var window = Window(name: "history english and Return", from: Date())
        try target.line("issue")
        usleep(300_000)
        try target.key(enter)
        sleep(3)
        window.to = Date()
        windows.append(window)
        let address = anyBar(pid) ?? ""
        let query = URLComponents(string: address.contains("://") ? address : "https://" + address)?.queryItems?.first { $0.name == "q" }?.value
        lines.append((window.name, query.map { "searched [\($0)]" } ?? "no search seen; the address bar holds \(address.utf16.count) characters"))
    } catch {
        print("STOP: \(error)")
        status = 3
    }

    if let browser {
        browser.terminate()
        for _ in 0..<50 where !browser.isTerminated { usleep(100_000) }
        if !browser.isTerminated { browser.forceTerminate() }
        usleep(500_000)
    }
    proxy.stop()
    if marks {
        CFPreferencesSetAppValue("DebugShapes" as CFString, shapes, domain)
        CFPreferencesAppSynchronize(domain)
    }
    if let previous = source(before) { TISSelectInputSource(previous) }
    try? FileManager.default.removeItem(at: profile)
    let seen = marks ? counts(windows) : [:]
    for (name, line) in lines {
        print("omnibox \(name): \(line)\(seen[name].map { " | " + $0 } ?? "")")
    }
    print("omnibox: \(proxy.refused) requests refused by the proxy, none left the machine")
    return status
}

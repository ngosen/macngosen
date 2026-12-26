// Serves one page with an ordinary and a password field to a browser on this
// machine, and compares the real values the page reports. The page is the
// witness: it says which element has focus and what each field holds.

import AppKit
import Carbon
import Network

final class PageServer: @unchecked Sendable {
    let token = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
    let mark: String
    private let lock = NSLock()
    private var listener: NWListener!
    private var state: [String: Any] = [:]
    private var stateAt = Date.distantPast
    private var commands: [String] = []
    private var sequence = 0
    private var strangers = 0
    private(set) var port: UInt16 = 0

    init(mark: String) { self.mark = mark }

    func start() throws {
        let parameters = NWParameters.tcp
        // This machine only.
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: parameters)
        listener.newConnectionHandler = { [weak self] connection in
            connection.start(queue: .global())
            self?.read(connection, Data())
        }
        let ready = DispatchSemaphore(value: 0)
        listener.stateUpdateHandler = { state in if case .ready = state { ready.signal() } }
        listener.start(queue: .global())
        guard ready.wait(timeout: .now() + 5) == .success, let port = listener.port?.rawValue else { throw Failure("the page server did not start") }
        self.port = port
    }

    func stop() { listener?.cancel() }

    var url: String { "http://127.0.0.1:\(port)/\(token)/" }

    /// What the page last reported, if it is recent.
    func latest() -> [String: Any]? {
        lock.lock()
        defer { lock.unlock() }
        return Date().timeIntervalSince(stateAt) < 0.6 ? state : nil
    }

    /// A request that is not the page's own: the run is void.
    func unexpected() -> Int {
        lock.lock()
        defer { lock.unlock() }
        return strangers
    }

    /// Hands commands to the page and waits until it has run them.
    func send(_ list: [String]) throws {
        lock.lock()
        sequence += 1
        commands = list
        let wanted = sequence
        lock.unlock()
        for _ in 0..<60 {
            usleep(50_000)
            if latest()?["seq"] as? Int == wanted { return }
        }
        throw Failure("the page did not answer")
    }

    private func read(_ connection: NWConnection, _ buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65536) { [weak self] data, _, done, error in
            guard let self, error == nil else { return connection.cancel() }
            var buffer = buffer
            if let data { buffer.append(data) }
            guard buffer.count < 65536 else { return connection.cancel() }
            if let response = self.respond(buffer) {
                connection.send(content: response, completion: .contentProcessed { _ in connection.cancel() })
            } else if done {
                connection.cancel()
            } else {
                self.read(connection, buffer)
            }
        }
    }

    /// The reply, or nil while the request is incomplete.
    private func respond(_ data: Data) -> Data? {
        guard let split = data.range(of: Data("\r\n\r\n".utf8)), let head = String(data: data[..<split.lowerBound], encoding: .utf8) else { return nil }
        let lines = head.components(separatedBy: "\r\n")
        let request = lines[0].split(separator: " ").map(String.init)
        var headers: [String: String] = [:]
        for line in lines.dropFirst() {
            let parts = line.split(separator: ":", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
            if parts.count == 2 { headers[parts[0].lowercased()] = parts[1] }
        }
        let body = data[split.upperBound...]
        if let length = Int(headers["content-length"] ?? "0"), body.count < length { return nil }
        guard request.count >= 2 else { return reply(400, "text/plain", "") }
        let origin = "http://127.0.0.1:\(port)"

        // Browsers ask for this by themselves.
        if request[1] == "/favicon.ico" { return reply(404, "text/plain", "") }
        guard headers["host"] == "127.0.0.1:\(port)" else { return stranger() }
        if request[0] == "GET", request[1] == "/\(token)/" {
            return reply(200, "text/html; charset=utf-8", page)
        }
        if request[0] == "POST", request[1] == "/\(token)/state", headers["origin"] == origin,
            let report = try? JSONSerialization.jsonObject(with: body) as? [String: Any]
        {
            lock.lock()
            state = report
            stateAt = Date()
            let answer: [String: Any] = ["seq": sequence, "cmds": commands]
            lock.unlock()
            let json = (try? JSONSerialization.data(withJSONObject: answer)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
            return reply(200, "application/json", json)
        }
        return stranger()
    }

    private func stranger() -> Data {
        lock.lock()
        strangers += 1
        lock.unlock()
        return reply(403, "text/plain", "")
    }

    private func reply(_ code: Int, _ type: String, _ body: String) -> Data {
        let bytes = Data(body.utf8)
        var data = Data("HTTP/1.1 \(code) X\r\nContent-Type: \(type)\r\nContent-Length: \(bytes.count)\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n".utf8)
        data.append(bytes)
        return data
    }

    private var page: String {
        """
        <!doctype html><meta charset="utf-8"><title>\(mark)</title>
        <input id="plain" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" size="60">
        <input id="secret" type="password" autocomplete="new-password" size="60">
        <textarea id="area" autocapitalize="off" autocorrect="off" spellcheck="false" cols="60" rows="3"></textarea>
        <div id="page" tabindex="0" style="outline:none">.</div>
        <div id="rich" contenteditable="true" autocapitalize="off" autocorrect="off" spellcheck="false" style="border:1px solid #888;min-height:2em"></div>
        <script>
        const plain = document.getElementById('plain'), secret = document.getElementById('secret');
        const area = document.getElementById('area'), rich = document.getElementById('rich');
        // Not a text box: what its keydown hears is what a page shortcut would get.
        const page = document.getElementById('page');
        let heard = '';
        page.addEventListener('keydown', e => { if (e.key.length === 1) heard += e.key; });
        let seq = 0;
        function run(c) {
          if (c === 'reset') { plain.value = ''; secret.value = ''; secret.type = 'password'; area.value = ''; rich.textContent = ''; heard = ''; }
          else if (c === 'show') secret.type = 'text';
          else if (c === 'hide') secret.type = 'password';
          else if (c === 'plain') plain.focus();
          else if (c === 'secret') secret.focus();
          else if (c === 'area') area.focus();
          else if (c === 'rich') rich.focus();
          else if (c === 'page') page.focus();
          else if (c === 'blur') document.activeElement.blur();
        }
        async function tick() {
          const a = document.activeElement;
          try {
            const r = await fetch('state', { method: 'POST', body: JSON.stringify({
              focus: document.hasFocus(), active: a ? a.id : '', plain: plain.value, secret: secret.value, area: area.value, rich: rich.textContent, page: heard, type: secret.type, seq }) });
            const c = await r.json();
            if (c.seq > seq) { for (const x of c.cmds) run(x); seq = c.seq; }
          } catch (e) {}
          setTimeout(tick, 50);
        }
        tick();
        </script>
        """
    }
}

struct WebCase {
    let name: String
    let field: String
    let before: [String]
    let steps: (Target, PageServer) throws -> Void
    let marks: String
    let abc: String
    /// A fake password typed into the password field first, without
    /// leaving the browser, as after a login form.
    var afterPassword = false
}

/// The ordinary cases, for one kind of field.
func ordinaryCases(_ field: String) -> [WebCase] {
    [
        WebCase(name: "\(field) sentence", field: field, before: [], steps: { target, _ in try target.line("xin chaof banj") }, marks: "xin chào bạn", abc: "xin chaof banj"),
        WebCase(
            name: "\(field) backspace", field: field, before: [],
            steps: { target, _ in
                try target.line("vieet")
                try target.key(backspace)
                try target.key(backspace)
                try target.line("eejt")
            }, marks: "việt", abc: "vieeejt"),
        WebCase(
            name: "\(field) mark after the space", field: field, before: [],
            steps: { target, _ in
                try target.line("vieet ")
                try target.key(backspace)
                try target.line("j ")
            }, marks: "việt ", abc: "vieetj "),
        WebCase(name: "\(field) english", field: field, before: [], steps: { target, _ in try target.line("issue ") }, marks: "issue ", abc: "issue "),
        // The caret moved into the text: the letter goes in where it
        // stands and nothing around it changes.
        WebCase(
            name: "\(field) caret inside", field: field, before: [],
            steps: { target, _ in
                try target.line("ab cd")
                try target.key(123)
                try target.key(123)
                usleep(200_000)
                try target.line("s")
            }, marks: "ab scd", abc: "ab scd"),
        WebCase(
            name: "\(field) caret before the last letter", field: field, before: [],
            steps: { target, _ in
                try target.line("ab cd")
                try target.key(123)
                usleep(200_000)
                try target.line("s")
            }, marks: "ab csd", abc: "ab csd"),
        // The page empties the field and the next word is typed at once,
        // as in a chat box after a message is sent.
        WebCase(
            name: "\(field) emptied by the page", field: field, before: [],
            steps: { target, server in
                try target.line("chaof")
                try server.send(["reset", field])
                usleep(150_000)
                try target.line("banj as")
            }, marks: "bạn á", abc: "banj as"),
    ]
}

let webCases =
    ordinaryCases("plain") + ordinaryCases("area") + ordinaryCases("rich") + passwordCases
    + [
        // Enter in the middle of a word ends the word and breaks the line.
        WebCase(
            name: "area enter after a word", field: "area", before: [],
            steps: { target, _ in
                try target.line("chaof")
                try target.key(enter)
                try target.line("banj ")
            }, marks: "chào\nbạn ", abc: "chaof\nbanj "),
        // A one-word search: the English word is whole again when Enter
        // arrives.
        WebCase(
            name: "area english and enter", field: "area", before: [],
            steps: { target, _ in
                try target.line("issue")
                try target.key(enter)
            }, marks: "issue\n", abc: "issue\n"),
        // The line typed after that Enter.
        WebCase(
            name: "area line after english and enter", field: "area", before: [],
            steps: { target, _ in
                try target.line("issue")
                try target.key(enter)
                try target.line("as banj vieetj ")
            }, marks: "issue\ná bạn việt ", abc: "issue\nas banj vieetj "),
        // No text box has the focus: the keys are the page's own (its shortcuts).
        WebCase(name: "page keys outside a text box", field: "page", before: [], steps: { target, _ in try target.line("banj k") }, marks: "banj k", abc: "banj k"),
        WebCase(
            name: "plain after a password", field: "plain", before: [], steps: { target, _ in try target.line("vieejt") }, marks: "việt", abc: "vieejt",
            afterPassword: true)
    ]

let passwordCases = [
    // Fake passwords from here on. A password bans rewriting for the session.
    WebCase(name: "password hidden", field: "secret", before: [], steps: { target, _ in try target.line("banj as") }, marks: "banj as", abc: "banj as"),
    WebCase(
        name: "password shown midway", field: "secret", before: [],
        steps: { target, server in
            try target.line("ban")
            try server.send(["show"])
            usleep(300_000)
            try target.line("j as")
        }, marks: "banj as", abc: "banj as"),
]

/// Shown before the first key: nothing tells it from an ordinary field.
/// Run on its own, in a fresh session, and reported, not judged.
let shownFirst = WebCase(
    name: "password shown before the first key", field: "secret", before: ["show"], steps: { target, _ in try target.line("banj as") }, marks: "banj as",
    abc: "banj as")

/// A profile made for the run, without the pages and questions of a first start.
func firefoxProfile() throws -> URL {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("measure-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    let settings = [
        "browser.shell.checkDefaultBrowser": "false", "browser.aboutwelcome.enabled": "false", "browser.startup.page": "0",
        "browser.startup.homepage_override.mstone": "\"ignore\"", "datareporting.policy.dataSubmissionEnabled": "false",
        "datareporting.policy.dataSubmissionPolicyBypassNotification": "true", "termsofuse.bypassNotification": "true",
        "app.update.enabled": "false", "signon.rememberSignons": "false", "browser.search.suggest.enabled": "false", "browser.urlbar.suggest.searches": "false", "browser.sessionstore.resume_from_crash": "false",
    ]
    let text = settings.map { "user_pref(\"\($0.key)\", \($0.value));\n" }.joined()
    try text.write(to: folder.appendingPathComponent("user.js"), atomically: true, encoding: .utf8)
    return folder
}

func runWeb(bundle: String, mode: String) -> Int32 {
    var settle: useconds_t = 300_000
    if let at = CommandLine.arguments.firstIndex(of: "--settle-ms"), at + 1 < CommandLine.arguments.count, let ms = UInt32(CommandLine.arguments[at + 1]) {
        settle = ms * 1000
    }
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    let before = currentSource()
    let mark = "mn" + UUID().uuidString.prefix(8).lowercased()
    let server = PageServer(mark: mark)
    var status: Int32 = 0
    var opened = false
    var profile: URL?
    let tidy = Tidy(bundle: bundle)
    var wantedField = ""
    let target = Target(owner: .bundle(bundle), mark: mark) {
        guard server.unexpected() == 0 else { throw Failure("the page server got a request that is not the page's") }
        guard let state = server.latest() else { throw Failure("the page stopped reporting") }
        guard state["focus"] as? Bool == true, state["active"] as? String == wantedField else {
            throw Failure("the caret is not in the field under test")
        }
    }
    do {
        try server.start()
        try select(mode == "abc" ? "com.apple.keylayout.ABC" : inputMethod)
        let wanted = currentSource()
        Plain.begin(bundle)
        Method.begin()
        allSwitched.forEach { $0.begin() }
        // A window of its own where the browser has one to give; the user's
        // tabs are not touched.
        if bundle == "com.apple.Safari" {
            try run("/usr/bin/open", ["-b", bundle, server.url])
        } else if bundle.hasPrefix("org.mozilla.") {
            let made = try firefoxProfile()
            profile = made
            try run("/usr/bin/open", ["-n", "-b", bundle, "--args", "--profile", made.path, "--new-instance", server.url])
        } else if CommandLine.arguments.contains("--own-profile") {
            let made = FileManager.default.temporaryDirectory.appendingPathComponent("measure-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: made, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
            profile = made
            try run(
                "/usr/bin/open",
                [
                    "-n", "-b", bundle, "--args", "--user-data-dir=\(made.path)", "--no-first-run", "--no-default-browser-check",
                    "--use-mock-keychain", "--new-window", server.url,
                ])
        } else {
            try run("/usr/bin/open", ["-n", "-b", bundle, "--args", "--new-window", server.url])
        }
        opened = true
        // --type "a,b,c": each piece typed into a freshly emptied field and
        // only reported, to find the key at which a result goes wrong.
        var cases = mode == "shown-first" ? [shownFirst] : webCases
        if mode == "switched" {
            cases = [
                WebCase(
                    name: "listed in mid-word", field: "plain", before: [],
                    steps: { target, _ in
                        try target.line("vie")
                        Plain.on(bundle)
                        try target.line("e")
                        Plain.off()
                        try target.line("jt")
                    }, marks: "việt", abc: "vieejt")
            ]
        }
        if Method.vni, mode == "marks" {
            cases = ["plain", "area", "rich"].flatMap { field in
                vniLines.map { line in
                    WebCase(name: "\(field) vni \(line.0)", field: field, before: [], steps: { target, _ in try target.line(line.1) }, marks: line.2, abc: line.1)
                }
            }
        }
        if optionLines() != nil, mode == "marks" {
            cases = ["plain", "area", "rich"].enumerated().flatMap { at, field in
                (optionLines(at) ?? []).map { line in
                    WebCase(name: "\(field) \(line.0)", field: field, before: [], steps: { target, _ in try target.option(line.1) }, marks: line.2, abc: line.1)
                }
            }
        }
        if let at = CommandLine.arguments.firstIndex(of: "--type"), at + 1 < CommandLine.arguments.count {
            cases = CommandLine.arguments[at + 1].split(separator: ",").map { piece in
                WebCase(name: "typed \(piece.count) keys", field: "plain", before: [], steps: { target, _ in try target.line(String(piece)) }, marks: "", abc: "")
            }
        }
        for test in cases {
            wantedField = test.field
            var ready = false
            for _ in 0..<80 where !ready {
                usleep(150_000)
                guard server.latest() != nil else { continue }
                // Leaving the field first ends a word still being composed.
                try? server.send(["blur", "reset"] + test.before + [test.field])
                ready = (try? target.check()) != nil
            }
            guard ready else { throw Failure("the page did not take focus for \(test.name)") }
            if test.afterPassword {
                wantedField = "secret"
                try server.send(["secret"])
                usleep(500_000)
                try target.line("banj as")
                usleep(300_000)
                wantedField = test.field
                try server.send([test.field])
                usleep(300_000)
            }
            // macOS itself switches to a Latin keyboard inside a password field.
            // Leaving a password field, the system takes a moment to give
            // the keyboard back.
            if test.field != "secret" {
                for _ in 0..<20 where currentSource() != wanted { usleep(100_000) }
                guard currentSource() == wanted else { throw Failure("input source changed to \(currentSource())") }
            }
            // A browser hands the field to the input method a moment after
            // the page gives it the caret.
            usleep(settle)
            try test.steps(target, server)
            // Time for a screenshot of the field as it stands.
            if let at = CommandLine.arguments.firstIndex(of: "--hold-ms"), at + 1 < CommandLine.arguments.count, let ms = UInt32(CommandLine.arguments[at + 1]) {
                print("holding \(test.name)")
                fflush(stdout)
                usleep(ms * 1000)
            }
            usleep(700_000)
            // An editable block ends a line with a no-break space.
            let got = (server.latest()?[test.field] as? String)?.replacingOccurrences(of: "\u{a0}", with: " ")
            let want = mode == "marks" ? test.marks : test.abc
            if mode == "switched", got == test.marks || got == test.abc {
                print("web \(test.name): ok [\(got ?? "")]")
            } else if mode == "shown-first" {
                print("web \(test.name): observed [\(got ?? "no value")]")
            } else if got == want {
                print("web \(test.name): ok [\(want)]")
            } else {
                print("web \(test.name): WRONG got [\(got ?? "no value")] want [\(want)]")
                status = 1
            }
        }
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    // Close the tab only while it is provably ours and in front.
    if opened {
        wantedField = ""
        // Emptied first: Safari offers to save a password left in a field
        // and keeps the window open until it is answered.
        try? server.send(["blur", "reset"])
        usleep(400_000)
        if (try? target.check()) != nil { try? press(13, command: true) }
    }
    usleep(300_000)
    server.stop()
    tidy.finish()
    if let profile { try? FileManager.default.removeItem(at: profile) }
    status = max(status, Plain.end())
    if let previous = source(before) { TISSelectInputSource(previous) }
    return status
}

import AppKit
import Carbon
import Foundation

// `measure docs <bundle> <url> marks|abc`: types at the end of an online
// document the maintainer keeps for tests, in a browser window opened here,
// reads it back as plain text over the network, and takes its own typing
// back with Undo, which cannot reach past this session.

private let tab: CGKeyCode = 48
private let down: CGKeyCode = 125
private let up: CGKeyCode = 126

/// The export sometimes times out: asked up to three times.
private func fetch(_ address: String) -> String? {
    for _ in 0..<3 {
        if let text = fetchOnce(address) { return text }
        sleep(3)
    }
    return nil
}

private func fetchOnce(_ address: String) -> String? {
    guard let url = URL(string: address) else { return nil }
    var text: String?
    let done = DispatchSemaphore(value: 0)
    var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: 20)
    request.httpShouldHandleCookies = false
    URLSession(configuration: .ephemeral).dataTask(with: request) { data, response, _ in
        if (response as? HTTPURLResponse)?.statusCode == 200, let data { text = String(data: data, encoding: .utf8) }
        done.signal()
    }.resume()
    done.wait()
    return text?.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\u{feff}", with: "")
}

/// The whole clipboard, to put back after a table went through it.
func clipboard() -> [[NSPasteboard.PasteboardType: Data]] {
    (NSPasteboard.general.pasteboardItems ?? []).map { item in
        var kept: [NSPasteboard.PasteboardType: Data] = [:]
        for type in item.types { kept[type] = item.data(forType: type) }
        return kept
    }
}

func restore(_ kept: [[NSPasteboard.PasteboardType: Data]]) {
    NSPasteboard.general.clearContents()
    NSPasteboard.general.writeObjects(
        kept.map { types in
            let item = NSPasteboardItem()
            for (type, data) in types { item.setData(data, forType: type) }
            return item
        })
}

private var docsWithMarks = false

private struct DocsStep {
    let name: String
    let run: (Target) throws -> Void
}

private func typeLine(_ text: String) -> (Target) throws -> Void {
    { target in
        try target.line(text)
        try target.key(enter)
    }
}

private let docsSteps = [
    DocsStep(name: "probe", run: typeLine("ok")),
    DocsStep(name: "sentence", run: typeLine("tieengs vieetj cos daaus")),
    DocsStep(name: "english", run: typeLine("issue as")),
    DocsStep(
        name: "back",
        run: { target in
            try target.line("toan ")
            try target.key(backspace)
            try target.line("s")
            try target.key(enter)
        }),
    // Backspace into finished words, then more words on the line.
    DocsStep(
        name: "words after a backspace",
        run: { target in
            try target.line("xin banj ")
            try target.key(backspace)
            try target.key(backspace)
            try target.line("n vieetj nam cos")
            try target.key(enter)
        }),
    DocsStep(name: "the line after", run: typeLine("tieengs ddaay")),
    DocsStep(
        name: "a pause, then a word erased",
        run: { target in
            try target.line("xin banj ")
            sleep(2)
            for _ in 0..<4 { try target.key(backspace) }
            try target.line("chaof banj vieetj")
            try target.key(enter)
        }),
    DocsStep(
        name: "most of a line erased",
        run: { target in
            try target.line("mootj hai ba ")
            for _ in 0..<10 { try target.key(backspace) }
            sleep(2)
            try target.line("ootj vieetj nam")
            try target.key(enter)
        }),
    DocsStep(
        name: "arrows",
        run: { target in
            try target.line("xin ")
            try target.key(123)
            try target.key(124)
            try target.key(backspace)
            try target.line(" banj vieetj")
            try target.key(enter)
        }),
    // Keys typed with another keyboard are not seen by the input method:
    // what it remembers of the first letter must not be used after them.
    DocsStep(
        name: "keyboard switched after the first letter",
        run: { target in
            try target.line("m")
            // Measured: now and then Chrome ends the session at a switch made by this tool and
            // sends the input method no key for the rest of the run, waiting or not. `--no-switch`
            // keeps that out of a run about something else.
            let switches = docsWithMarks && !CommandLine.arguments.contains("--no-switch")
            if switches { try select("com.apple.keylayout.ABC"); usleep(500_000) }
            try target.line("o")
            if switches { try select(inputMethod); usleep(500_000) }
            try target.line("i")
            try target.key(enter)
        }),
    DocsStep(
        name: "table",
        run: { target in
            let kept = clipboard()
            defer { restore(kept) }
            NSPasteboard.general.clearContents()
            let html = "<table><tr><td>c1</td><td>c2</td></tr><tr><td>c3</td><td>c4</td></tr></table>"
            NSPasteboard.general.setData(Data(html.utf8), forType: .html)
            try target.key(9, command: true)
            sleep(3)
        }),
    // Measured with the plain keyboard: after the paste the caret is in a
    // cell below the table's own; Up from there is the end of the third
    // cell; Tab selects the next cell's text.
    DocsStep(name: "cell after paste", run: { target in try target.line("tieengs") }),
    DocsStep(name: "up into a cell with text", run: { target in try target.key(up); usleep(400_000); try target.line(" vieetj") }),
    DocsStep(name: "tab to the next cell", run: { target in try target.key(tab); usleep(400_000); try target.line("nhaanj") }),
    DocsStep(
        name: "back one cell",
        run: { target in
            try target.check()
            try press(tab, shift: true)
            usleep(400_000)
            try target.line("ddaay")
        }),
    DocsStep(
        name: "two cells on",
        run: { target in
            try target.key(tab)
            try target.key(tab)
            usleep(400_000)
            try target.line("laf caau")
        }),
    DocsStep(
        name: "back and forth without a pause",
        run: { target in
            try target.check()
            try press(tab, shift: true)
            try target.line("cos")
            try target.key(tab)
            try target.line("daaus")
        }),
]

// The body lines, then the table's cells in the order the export gives
// them. The plain list is what the plain keyboard was measured to leave.
private let docsPlain = ["ok", "tieengs vieetj cos daaus", "issue as", "toans", "xin bann vieetj nam cos", "tieengs ddaay", "xin chaof banj vieetj", "mooootj vieetj nam", "xin banj vieetj", "moi", "c1", "c2", "c3", "ddaay", "cos", "daaus", "tieengs"]
// Known limit: a word that is the document's already is not reopened by
// Backspace, so the fourth line keeps its plain spelling.
private let docsMarks = ["ok", "tiếng việt có dấu", "issue á", "toans", "xin bạn việt nam có", "tiếng đây", "xin chào bạn việt", "một việt nam", "xin bạn việt", "moi", "c1", "c2", "c3", "đây", "có", "dấu", "tiếng"]

func runDocs(bundle: String, url: String, marks: Bool) -> Int32 {
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    guard url.hasPrefix("https://docs.google.com/document/d/"), let cut = url.range(of: "/edit") else {
        print("STOP: the address must be a Google Docs document (…/edit)")
        return 3
    }
    docsWithMarks = marks
    let export = String(url[..<cut.lowerBound]) + "/export?format=txt"
    let page = String(url[..<cut.upperBound])
    let before = currentSource()
    var status: Int32 = 0
    var opened = false
    let tidy = Tidy(bundle: bundle)
    var profile: URL?
    let target = Target(owner: .bundle(bundle), mark: "Google") {
        guard let front = focusedApplication() else { throw Failure("the application with focus cannot be told") }
        let title = focusedTitle(of: front.pid)
        guard title.contains("Google Docs") || title.contains("Google Tài liệu") else {
            throw Failure("the focused window is not a document: [\(title)]")
        }
    }
    var original: String?
    do {
        guard let start = fetch(export) else { throw Failure("the document cannot be read back") }
        original = start
        try select(marks || Plain.active ? inputMethod : "com.apple.keylayout.ABC")
        Plain.begin(bundle)
        Language.begin()
        if bundle.hasPrefix("org.mozilla.") {
            let made = try firefoxProfile()
            profile = made
            try run("/usr/bin/open", ["-n", "-b", bundle, "--args", "--profile", made.path, "--new-instance", page])
        } else {
            try run("/usr/bin/open", ["-n", "-b", bundle, "--args", "--new-window", page])
        }
        opened = true
        var ready = false
        for _ in 0..<60 where !ready {
            usleep(500_000)
            ready = (try? target.check()) != nil
        }
        guard ready else {
            // The window opened here is the one in front: its title tells why it was not taken.
            let front = focusedApplication()
            let title = front.map { $0.bundle == bundle ? focusedTitle(of: $0.pid) : "another application: \($0.bundle)" } ?? "unknown"
            throw Failure("the document window did not come to the front; in front: [\(title)]")
        }
        // Keys typed before the page is ready are lost. A new Firefox profile has nothing cached.
        sleep(profile == nil ? 10 : 25)
        // To the end of the document, on a line of its own.
        try target.key(down, command: true)
        try target.key(enter)
        let listed = DocsStep(
            name: "listed after the first letter",
            run: { target in
                try target.line("m")
                Plain.on(bundle)
                try target.line("o")
                Plain.off()
                try target.line("i")
                try target.key(enter)
            })
        let languageSteps = languageLines.map { line in
            DocsStep(name: line.0, run: { target in try target.language(line.1); try target.key(enter) })
        }
        for step in Plain.mode == "switched" ? [listed] : Language.on ? languageSteps : docsSteps {
            sleep(2)
            try step.run(target)
        }
        sleep(6)
        guard let got = fetch(export) else { throw Failure("the document cannot be read back after typing") }
        // In Firefox the caret stays at the top of the document, before its text.
        let old = start.drop { $0 == "\u{FEFF}" }
        let typed: Substring
        if got.hasPrefix(start) {
            typed = got.dropFirst(start.count)
        } else if got.hasSuffix(old) {
            typed = got.dropLast(old.count).drop { $0 == "\u{FEFF}" }
        } else {
            // Lengths and places only: the text may be the user's.
            let kept = start.split(separator: "\n").filter { got.contains($0) }.count
            throw Failure("the text that was there before has changed: \(start.count) characters, now \(got.count); lines kept \(kept)")
        }
        let added = typed.split(separator: "\n", omittingEmptySubsequences: false)
        let rows = added.map { $0.replacingOccurrences(of: "\t", with: "") }.filter { !$0.isEmpty }
        let want = Plain.mode == "switched" ? ["moi"] : Language.on ? languageLines.map { $0.2 } : marks ? docsMarks : docsPlain
        for (number, row) in rows.enumerated() {
            let wanted = number < want.count ? want[number] : "nothing"
            if row == wanted {
                print("docs \(number): ok [\(row)]")
            } else {
                print("docs \(number): WRONG got [\(row)] want [\(wanted)]")
                status = 1
            }
        }
        if rows.count != want.count {
            print("docs: \(rows.count) lines, expected \(want.count)")
            status = 1
        }
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    // Take the typing back. Undo ends where this session began.
    if opened, let original {
        var clean = fetch(export) == original
        for _ in 0..<30 where !clean {
            guard (try? target.check()) != nil else { break }
            for _ in 0..<15 { try? target.key(6, command: true) }
            sleep(3)
            clean = fetch(export) == original
        }
        if !clean {
            print("docs: the document is not as it was before the run")
            status = max(status, 1)
        }
    }
    if opened, (try? target.check()) != nil { try? press(13, command: true) }
    usleep(300_000)
    tidy.finish()
    if let profile { try? FileManager.default.removeItem(at: profile) }
    status = max(status, Plain.end())
    if let previous = source(before) { TISSelectInputSource(previous) }
    return status
}

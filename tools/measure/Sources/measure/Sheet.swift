import Carbon
import Foundation

// `measure sheet <bundle> <url> marks|abc`: types into an online
// spreadsheet the maintainer keeps for tests, in a browser window opened
// here, and reads the tab back as CSV over the network: the clipboard is
// not used.

private let tab: CGKeyCode = 48

private struct SheetCase {
    let name: String
    let steps: (Target) throws -> Void
    let marks: [String]
    let abc: [String]
}

private func cells(_ words: [String], then key: CGKeyCode) -> (Target) throws -> Void {
    { target in
        for word in words {
            try target.line(word)
            try target.key(key)
            usleep(250_000)
        }
    }
}

private let typedWords = ["tieengs", "vieetj", "nhaanj", "ddaay", "laf", "caau"]
private let markedWords = ["tiếng", "việt", "nhận", "đây", "là", "câu"]

private let sheetCases = [
    // Proves the keys reach the grid before anything is judged.
    SheetCase(name: "probe", steps: cells(["ok"], then: enter), marks: ["ok"], abc: ["ok"]),
    SheetCase(name: "enter", steps: cells(typedWords, then: enter), marks: markedWords, abc: typedWords),
    SheetCase(
        name: "tab",
        steps: { target in
            // Enter after the last cell returns to the first column.
            try cells(Array(typedWords.dropLast()), then: tab)(target)
            try cells([typedWords[typedWords.count - 1]], then: enter)(target)
        }, marks: [markedWords.joined(separator: ",")], abc: [typedWords.joined(separator: ",")]),
    SheetCase(name: "sentence", steps: cells(["xin chaof banj"], then: enter), marks: ["xin chào bạn"], abc: ["xin chaof banj"]),
    // Enter moves to the next cell: the English word must be whole in its own.
    SheetCase(name: "english", steps: cells(["issue", "vieejt"], then: enter), marks: ["issue", "việt"], abc: ["issue", "vieejt"]),
    SheetCase(
        name: "back",
        steps: { target in
            try target.line("toan ")
            try target.key(backspace)
            try target.line("s")
            try target.key(enter)
        }, marks: ["toán"], abc: ["toans"]),
]

private func export(_ url: String) -> String? {
    guard let parts = URLComponents(string: url), let gid = parts.fragment?.split(separator: "=").last,
        let base = url.range(of: "/edit").map({ String(url[..<$0.lowerBound]) }),
        let address = URL(string: "\(base)/export?format=csv&gid=\(gid)")
    else { return nil }
    var text: String?
    let done = DispatchSemaphore(value: 0)
    var request = URLRequest(url: address, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: 20)
    request.httpShouldHandleCookies = false
    URLSession(configuration: .ephemeral).dataTask(with: request) { data, response, _ in
        if (response as? HTTPURLResponse)?.statusCode == 200, let data { text = String(data: data, encoding: .utf8) }
        done.signal()
    }.resume()
    done.wait()
    return text?.replacingOccurrences(of: "\r\n", with: "\n")
}

func runSheet(bundle: String, url: String, marks: Bool) -> Int32 {
    if let stop = preflight(allowOtherTools: CommandLine.arguments.contains("--allow-other-tools")) { return stop }
    guard url.hasPrefix("https://docs.google.com/spreadsheets/d/"), url.contains("#gid=") else {
        print("STOP: the address must be a Google Sheets tab (…/edit#gid=N)")
        return 3
    }
    let before = currentSource()
    var status: Int32 = 0
    var opened = false
    let tidy = Tidy(bundle: bundle)
    // The window in front must be the spreadsheet: its title names the
    // product in the browser's language.
    let target = Target(owner: .bundle(bundle), mark: "Google") {
        guard let front = focusedApplication() else { throw Failure("the application with focus cannot be told") }
        let title = focusedTitle(of: front.pid)
        guard title.contains("Google Sheets") || title.contains("Google Trang tính") else {
            throw Failure("the focused window is not a spreadsheet: [\(title)]")
        }
    }
    do {
        guard let start = export(url) else { throw Failure("the tab cannot be read back") }
        guard start.isEmpty else { throw Failure("the tab is not empty: someone may be using it") }
        try select(marks ? inputMethod : "com.apple.keylayout.ABC")
        try run("/usr/bin/open", ["-n", "-b", bundle, "--args", "--new-window", url])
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
            throw Failure("the spreadsheet window did not come to the front; in front: [\(title)]")
        }
        // The grid takes the keyboard some time after the title shows.
        sleep(8)
        for test in sheetCases {
            // A pause as between a person's cells; also lets a save go out.
            sleep(2)
            try test.steps(target)
        }
        sleep(5)
        guard let got = export(url) else { throw Failure("the tab cannot be read back after typing") }
        // The export pads every row to the widest one.
        let rows = got.split(separator: "\n", omittingEmptySubsequences: false).map { row in
            var row = String(row)
            while row.hasSuffix(",") { row.removeLast() }
            return row
        }
        var at = 0
        for test in sheetCases {
            let want = marks ? test.marks : test.abc
            let have = Array(rows.dropFirst(at).prefix(want.count))
            at += want.count
            if have == want {
                print("sheet \(test.name): ok \(want)")
            } else {
                print("sheet \(test.name): WRONG got \(have) want \(want)")
                status = 1
            }
        }
        if rows.count != at {
            print("sheet: \(rows.count) rows, expected \(at)")
            status = 1
        }
        // Leave the tab empty for the next run.
        try target.key(0, command: true)
        try target.key(backspace)
        sleep(4)
        if export(url)?.isEmpty != true {
            print("sheet: the tab is not empty after the clean-up")
            status = max(status, 1)
        }
    } catch {
        print("STOP: \(error)")
        status = 3
    }
    if opened, (try? target.check()) != nil { try? press(13, command: true) }
    usleep(300_000)
    tidy.finish()
    if let previous = source(before) { TISSelectInputSource(previous) }
    return status
}

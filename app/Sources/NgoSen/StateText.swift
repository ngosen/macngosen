import Foundation

/// The stored settings as the backup code in Rust takes them: a line each, `v` for a value, `l` for
/// one item of a list, `k` for a chat abbreviation kept as typed. Apart from the preferences so
/// that `tools/state` can check it.
enum StateText {
    private static func plain(_ text: String) -> Bool { !text.contains { $0 == "\n" || $0 == "\t" } }

    /// Nil for a value the lines cannot carry.
    private static func lines(of name: String, _ value: Any) -> String? {
        switch value {
        case let items as [String]:
            // An item with a line break is none of Ngó Sen's making.
            return items.filter { !$0.contains("\n") }.map { "l\t\(name)\t\($0)\n" }.joined()
        case let text as String:
            return plain(text) ? "v\t\(name)\ttext\t\(text)\n" : nil
        case let number as NSNumber:
            return "v\t\(name)\tnumber\t\(number.intValue)\n"
        default:
            return nil
        }
    }

    static func write(_ values: [String: Any], kept: String) -> String {
        values.sorted { $0.key < $1.key }.compactMap { lines(of: $0.key, $0.value) }.joined()
            + kept.split(separator: "\n").map { "k\t\($0)\n" }.joined()
    }

    static func read(_ state: String) -> (values: [String: Any], kept: String) {
        var values: [String: Any] = [:], lists: [String: [String]] = [:], kept = ""
        for line in state.split(separator: "\n") {
            let parts = line.split(separator: "\t", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
            if parts.count == 2, parts[0] == "k" { kept += parts[1] + "\n" }
            guard parts.count == 3 else { continue }
            if parts[0] == "l" { lists[parts[1], default: []].append(parts[2]) }
            let value = parts[2].split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
            guard parts[0] == "v", value.count == 2 else { continue }
            values[parts[1]] = value[0] == "number" ? (Int(value[1]) ?? 0) as Any : value[1] as Any
        }
        values.merge(lists) { _, list in list }
        return (values, kept)
    }

    /// The names in `now` that `values` takes away. One the lines cannot carry was never offered to
    /// the backup and stays.
    static func gone(from now: [String: Any], in values: [String: Any]) -> [String] {
        now.filter { values[$0.key] == nil && lines(of: $0.key, $0.value) != nil }.map(\.key)
    }
}

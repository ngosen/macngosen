import Foundation

/// Keeps the user's keys in order while a word is replaced with pressed keys, where the text can
/// neither be edited by range nor read back.
///
/// Keys for the application (Backspaces as a rule) are posted, and after them the carrier, a key
/// nobody types. Posted keys come back to the input method like any other: when the carrier
/// arrives, those before it have reached the application, and the new text is handed over. Keys
/// of the user's that arrive earlier wait. They are worked off together with that text, so most
/// of them never need to be posted.
///
/// Measured: nothing put on a posted key (user data, time stamp, modifier bits) reaches an input
/// method, and a key pressed later can overtake a posted one. Only the carrier is certain.
final class KeyLine<Key: Equatable> {
    enum Answer: Equatable {
        /// Nothing to do with the line: a key typed by the user, whose turn it is.
        case user
        /// The application's.
        case pass
        /// It waits for its turn, or was the line's own.
        case taken
        /// The carrier is back: this text goes in, then `work` is due.
        case insert(String)
    }

    /// What a key of the user's does to the text.
    enum Step {
        case add(String)
        case replace(erase: Int, text: String)
        /// It is the application's: Enter, an arrow, a shortcut.
        case send
    }

    private let erase: Key
    private let carrier: Key
    private let post: (Key) -> Void
    /// The key posted for the application, how often, and how many the application has got.
    private var posted: (key: Key, count: Int)?
    private var passed = 0
    private var text = ""
    private var held: [Key] = []
    /// Keys still to be pressed before anything that waits is worked off.
    private var more: ArraySlice<(key: Key, count: Int)> = []
    private(set) var idle = true
    /// Moves on with every step: a line that stands still is found by it.
    private(set) var steps = 0

    init(erase: Key, carrier: Key, post: @escaping (Key) -> Void) {
        self.erase = erase
        self.carrier = carrier
        self.post = post
    }

    var waiting: Int { held.count }

    /// `step` is asked for each waiting key once the carrier is back, in the order typed.
    func meet(_ key: Key, step: (Key) -> Step) -> Answer {
        guard !idle else { return .user }
        steps += 1
        if key == carrier { return .insert(work(step)) }
        held.append(key)
        guard let posted, key == posted.key, passed < posted.count else { return .taken }
        // Its twin of the user's may have come first: to the application they are the same.
        passed += 1
        return .pass
    }

    /// `erase` characters go, `text` comes.
    func replace(erase count: Int, text: String) { send(erase, count, then: text) }

    /// What the user types waits until `press`.
    func hold() {
        idle = false
        steps += 1
    }

    /// Presses each key so often, one kind after the other; what the user types meanwhile waits.
    func press(_ keys: [(key: Key, count: Int)]) {
        guard let first = keys.first else { return }
        more = keys.dropFirst()
        send(first.key, first.count, then: "")
    }

    private func send(_ key: Key, _ count: Int, then text: String) {
        idle = false
        steps += 1
        posted = (key, count)
        passed = 0
        self.text = text
        for _ in 0..<count { post(key) }
        post(carrier)
    }

    private func work(_ step: (Key) -> Step) -> String {
        // The line's own keys were posted right before the carrier: they are the last of their kind.
        if let posted {
            for _ in 0..<min(posted.count, passed) {
                if let last = held.lastIndex(of: posted.key) { held.remove(at: last) }
            }
        }
        posted = nil
        if let next = more.popFirst() {
            send(next.key, next.count, then: "")
            return ""
        }
        idle = true
        var out = text
        while !held.isEmpty {
            let key = held.removeFirst()
            var next: (Key, Int, String)?
            switch step(key) {
            case .add(let more): out += more
            case .replace(let count, let more):
                let here = min(count, out.unicodeScalars.count)
                out.unicodeScalars.removeLast(here)
                if here == count { out += more } else { next = (erase, count - here, more) }
            case .send: next = (key, 1, "")
            }
            if let next {
                send(next.0, next.1, then: next.2)
                break
            }
        }
        return out
    }

    /// The carrier did not come back: what waits is posted as it was typed.
    func giveUp() {
        let left = held
        held = []
        more = []
        posted = nil
        idle = true
        steps += 1
        left.forEach(post)
    }
}

// Simulates typing through KeyLine: tools/check.sh compiles this with app/Sources/NgoSen/KeyLine.swift.
//
// The keys of a random text join the application's queue at random moments, and may overtake keys
// posted by the line; the result is compared with the keys typed one after the other.
struct Random: RandomNumberGenerator {
    var state: UInt64
    mutating func next() -> UInt64 {
        state ^= state << 13
        state ^= state >> 7
        state ^= state << 17
        return state
    }
}

let erase: Character = "<"
let enter: Character = "/"

/// A toy engine: "aa" is "â", "s" puts a tone on the vowel before it or before an "n".
func step(_ word: inout String, _ key: Character) -> (erase: Int, text: String)? {
    let tones: [Character: Character] = ["â": "ấ", "a": "á"]
    if key == "a", word.last == "a" {
        word.removeLast()
        word.append("â")
        return (1, "â")
    }
    if key == "s" {
        let tail = word.last == "n" ? "n" : ""
        if let vowel = word.dropLast(tail.count).last, let toned = tones[vowel] {
            word.removeLast(1 + tail.count)
            word += String(toned) + tail
            return (1 + tail.count, String(toned) + tail)
        }
    }
    word.append(key)
    return nil
}

func work(_ key: Character, _ word: inout String) -> KeyLine<Character>.Step {
    if key == erase {
        _ = word.popLast()
        return .replace(erase: 1, text: "")
    }
    if key == enter {
        word = ""
        return .send
    }
    if let edit = step(&word, key) { return .replace(erase: edit.erase, text: edit.text) }
    return .add(String(key))
}

func oneByOne(_ keys: [Character]) -> String {
    var text = "", word = ""
    for key in keys {
        switch work(key, &word) {
        case .add(let more): text += more
        case .send: text.append(key)
        case .replace(let count, let more): text = text.dropLast(count) + more
        }
    }
    return text
}

func queued(_ keys: [Character], overtaking: Bool, waits: Bool, _ random: inout Random) -> String {
    var queue: [(key: Character, own: Bool)] = []
    var text = "", word = ""
    let line = KeyLine<Character>(erase: erase, carrier: "C") { queue.append(($0, true)) }
    var left = keys[...]
    while !left.isEmpty || !queue.isEmpty {
        if !left.isEmpty, queue.isEmpty || Int.random(in: 0..<3, using: &random) > 0 {
            var at = queue.count
            while overtaking, at > 0, queue[at - 1].own, Bool.random(using: &random) { at -= 1 }
            queue.insert((left.removeFirst(), false), at: at)
            continue
        }
        let key = queue.removeFirst().key
        switch waits ? line.meet(key, step: { work($0, &word) }) : .user {
        case .pass: if key == erase { _ = text.popLast() } else { text.append(key) }
        case .taken: break
        case .insert(let more): text += more
        case .user:
            switch work(key, &word) {
            case .add(let more): text += more
            case .send: text.append(key)
            case .replace(let count, let more):
                if key == erase {
                    _ = text.popLast()
                } else if waits {
                    line.replace(erase: count, text: more)
                } else {
                    for _ in 0..<count { queue.append((erase, true)) }
                    text += more
                }
            }
        }
    }
    return line.idle ? text : "still waiting"
}

func wrong(_ alphabet: [Character], overtaking: Bool, waits: Bool = true) -> Int {
    var random = Random(state: 88_172_645_463_325_252)
    return (0..<20_000).filter { _ in
        let keys = (0..<Int.random(in: 1...14, using: &random)).map { _ in alphabet.randomElement(using: &random)! }
        return queued(keys, overtaking: overtaking, waits: waits, &random) != oneByOne(keys)
    }.count
}

let letters: [Character] = ["a", "a", "a", "n", "s", " "]
let all = letters + [enter, erase]
let results = (
    inOrder: wrong(all, overtaking: false), letters: wrong(letters, overtaking: true), all: wrong(all, overtaking: true),
    control: wrong(all, overtaking: false, waits: false)
)
print("wrong of 20000: in order \(results.inOrder), letters overtaking \(results.letters), any key overtaking \(results.all), without waiting \(results.control)")

/// A text put in with the caret left in it, then keys pressed that bring the caret behind it, with
/// `tail` after it; keys typed meanwhile.
func placed(_ keys: [Character], tail: Int, _ random: inout Random) -> String {
    let (end, back): (Character, Character) = ("v", "{")
    var queue: [Character] = []
    var text = Array("12345" + String(repeating: ".", count: tail)), caret = 2, word = "", left = keys[...]
    func add(_ more: String) {
        text.insert(contentsOf: more, at: caret)
        caret += more.count
    }
    let line = KeyLine<Character>(erase: erase, carrier: "C") { queue.append($0) }
    line.hold()
    while !left.isEmpty, Bool.random(using: &random) {
        guard line.meet(left.removeFirst(), step: { work($0, &word) }) == .taken else { return "not held" }
    }
    line.press([(end, 1)] + (tail > 0 ? [(back, tail)] : []))
    while !left.isEmpty || !queue.isEmpty {
        if !left.isEmpty, queue.isEmpty || Bool.random(using: &random) {
            queue.append(left.removeFirst())
            continue
        }
        let key = queue.removeFirst()
        func pass() {
            switch key {
            case end: caret = text.count
            case back: caret -= 1
            case erase: caret -= 1; text.remove(at: caret)
            default: add(String(key))
            }
        }
        switch line.meet(key, step: { work($0, &word) }) {
        case .pass: pass()
        case .taken: break
        case .insert(let more): add(more)
        case .user:
            switch work(key, &word) {
            case .add(let more): add(more)
            case .send: pass()
            case .replace(let count, let more): if key == erase { pass() } else { line.replace(erase: count, text: more) }
            }
        }
    }
    return line.idle ? String(text) : "still waiting"
}
var random = Random(state: 88_172_645_463_325_252)
var astray = 0
for _ in 0..<20_000 {
    let keys = (0..<Int.random(in: 0...8, using: &random)).map { _ in (letters + [enter]).randomElement(using: &random)! }
    let tail = Int.random(in: 0...3, using: &random)
    if placed(keys, tail: tail, &random) != "12345" + oneByOne(keys) + String(repeating: ".", count: tail) { astray += 1 }
}
print("caret brought behind a text: wrong \(astray) of 20000")
guard astray == 0 else { fatalError("typed in the wrong place") }
// A Backspace or Enter of the user's that lands among the posted ones cannot be told from them:
// a known limit. The control shows that the simulation sees keys out of order.
guard results.inOrder == 0, results.letters == 0, results.all < 300, results.control > 5_000 else { fatalError("keys out of order") }

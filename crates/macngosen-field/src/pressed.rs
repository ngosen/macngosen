//! Edits made with pressed keys, when keys of the user's get in between.
//!
//! In a terminal such as VS Code's the old end of a word is removed with Backspace keys the input
//! method presses, and the new end is typed as a key. Those keys go to the end of the queue: a key
//! the user typed before they were pressed, still waiting in it, reaches the terminal first, and a
//! Backspace takes that key's letter (measured: `doòg` for `dòng`). Holding keys back is no way
//! out, as such a terminal types a key although the input method took it.
//!
//! The keys pass the input method on their way, in the order the terminal gets them. So both lines
//! can be followed, the one shown and the one wanted, and once the pressed keys are all back the
//! difference is pressed as one more edit. The key that types text is the exception: macOS does not
//! show it to an input method (measured in VS Code, nor a change of modifiers posted there). So the
//! text is typed with its last character twice, and the Backspace that takes the second one tells
//! that it is in. Where a key of the user's came between that Backspace and the one before the
//! text, their order is not known.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Letter {
    Typed(char),
    /// One from before what is remembered, told apart from the others by its place only.
    Old,
    /// One of those around the unseen key: their number is known, not their order.
    Unsure,
}

/// The unseen key is on its way.
struct Unseen {
    text: String,
    /// Characters shown that stay whichever came first.
    sure: usize,
    /// A key of the user's came since.
    met: bool,
}

/// Characters remembered while no pressed key is due. A Backspace of the user's in between makes
/// a pressed one take a character from before the word, which is then typed again.
const KEPT: usize = 32;

/// The ends of the two lines. The same while no pressed key is due.
#[derive(Default)]
pub struct Pressed {
    shown: Vec<Letter>,
    wanted: Vec<Letter>,
    busy: bool,
    /// Pressed Backspaces still to come back, then the text.
    erases: usize,
    text: String,
    unseen: Option<Unseen>,
}

impl Pressed {
    /// Pressed keys are still to come back.
    pub fn busy(&self) -> bool {
        self.busy
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// A key of the user's rewrites its word: `text` is erase characters and the new end.
    /// `leaked`: the character the terminal types for that key all the same. Returns what to press.
    pub fn edit(&mut self, leaked: Option<char>, text: &str) -> Option<String> {
        for c in text.chars() {
            if c == '\u{7f}' {
                pop(&mut self.wanted, &mut self.shown);
            } else {
                self.wanted.push(Letter::Typed(c));
            }
        }
        self.shown.extend(leaked.map(Letter::Typed));
        self.met();
        if self.busy { None } else { self.press() }
    }

    /// A character of the user's went to the terminal as it is.
    pub fn typed(&mut self, c: char) {
        self.shown.push(Letter::Typed(c));
        self.wanted.push(Letter::Typed(c));
        self.met();
        if !self.busy {
            self.keep();
        }
    }

    /// So did a Backspace.
    pub fn erased(&mut self) {
        pop(&mut self.shown, &mut self.wanted);
        pop(&mut self.wanted, &mut self.shown);
        self.met();
    }

    fn met(&mut self) {
        if let Some(unseen) = &mut self.unseen {
            unseen.met = true;
            unseen.sure = unseen.sure.min(self.shown.len());
        }
    }

    /// A pressed Backspace is back and goes to the terminal. After the last one: what to press to
    /// put the line right, if keys got in between.
    pub fn back(&mut self) -> Option<String> {
        if let Some(unseen) = self.unseen.take() {
            if unseen.met {
                let unsure = self.shown.len() - unseen.sure + unseen.text.chars().count();
                self.shown.truncate(unseen.sure);
                self.shown.extend(std::iter::repeat_n(Letter::Unsure, unsure));
            } else {
                self.shown.extend(unseen.text.chars().map(Letter::Typed));
            }
        } else if self.erases == 0 {
            return None;
        } else {
            self.erases -= 1;
        }
        pop(&mut self.shown, &mut self.wanted);
        self.text_next();
        if self.erases == 0 && self.unseen.is_none() { self.press() } else { None }
    }

    fn text_next(&mut self) {
        if self.erases == 0 && !self.text.is_empty() {
            self.unseen = Some(Unseen { text: std::mem::take(&mut self.text), sure: self.shown.len(), met: false });
        }
    }

    fn keep(&mut self) {
        self.busy = false;
        self.wanted.drain(..self.wanted.len().saturating_sub(KEPT));
        self.shown.clone_from(&self.wanted);
    }

    fn press(&mut self) -> Option<String> {
        let same = self.shown.iter().zip(&self.wanted).take_while(|(a, b)| a == b).count();
        if same == self.shown.len().max(self.wanted.len()) {
            self.keep();
            return None;
        }
        // What is not remembered cannot be typed again.
        if self.wanted[same..].contains(&Letter::Old) {
            self.forget();
            return None;
        }
        self.busy = true;
        self.erases = self.shown.len() - same;
        self.text = self.wanted[same..].iter().filter_map(|l| if let Letter::Typed(c) = l { Some(*c) } else { None }).collect();
        let mut press = "\u{7f}".repeat(self.erases);
        if let Some(last) = self.text.chars().last() {
            self.text.push(last);
            press = press + &self.text + "\u{7f}";
        }
        self.text_next();
        Some(press)
    }
}

/// Takes the last character off one line. One that is not remembered is still on the other line.
fn pop(line: &mut Vec<Letter>, other: &mut Vec<Letter>) {
    if line.pop().is_none() {
        other.insert(0, Letter::Old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Answer;
    use crate::console::{Console, Sent};
    use std::collections::VecDeque;

    enum Key {
        User(char),
        Erase,
        Text(char),
    }

    /// Types `keys`; `arrivals` says how many more of the user's join the queue before each key is
    /// handled and before each one pressed. Returns the line.
    fn line(keys: &str, leaks: bool, correct: bool, mut arrivals: impl FnMut() -> usize) -> String {
        let (mut console, mut pressed) = (Console::new(), Pressed::default());
        let mut keys = keys.chars();
        let (mut queue, mut line) = (VecDeque::new(), String::new());
        loop {
            queue.extend(keys.by_ref().take(arrivals()).map(Key::User));
            let Some(key) = queue.pop_front().or_else(|| keys.next().map(Key::User)) else { return line };
            let press = match key {
                Key::User('<') => {
                    line.pop();
                    console.erased();
                    pressed.erased();
                    None
                }
                Key::User(c) => match console.key(c, || Answer::No) {
                    Sent::Pass => {
                        line.push(c);
                        pressed.typed(c);
                        None
                    }
                    Sent::Text(text) => {
                        if leaks {
                            line.push(c);
                        }
                        pressed.edit(leaks.then_some(c), &text)
                    }
                },
                Key::Erase => {
                    line.pop();
                    let more = pressed.back();
                    if !correct && more.is_some() {
                        pressed.forget();
                    }
                    more.filter(|_| correct)
                }
                // The input method is not shown this one.
                Key::Text(text) => {
                    line.push(text);
                    None
                }
            };
            let Some(press) = press else { continue };
            let text = press.trim_matches('\u{7f}');
            let erases = press.chars().take_while(|c| *c == '\u{7f}').count();
            let mut own: Vec<Key> = (0..erases).map(|_| Key::Erase).collect();
            if !text.is_empty() {
                own.extend(text.chars().map(Key::Text).chain([Key::Erase]));
            }
            for own in own {
                queue.push_back(own);
                queue.extend(keys.by_ref().take(arrivals()).map(Key::User));
            }
        }
    }

    const KEYS: &str = "dofng > a dduwowjc vafi<<i truwowngf hopwj, tieesngs Vieejt nhes";

    #[test]
    fn a_key_in_between_costs_a_letter_without_the_correction() {
        // The n is in the queue before the f is handled.
        let burst = |correct| {
            let mut n = 0;
            line("dofng", true, correct, move || {
                n += 1;
                if n == 3 { 2 } else { 0 }
            })
        };
        assert_eq!(burst(false), "doòg");
        assert_eq!(burst(true), "dòng");
    }

    #[test]
    fn the_line_is_right_whatever_gets_in_between() {
        for leaks in [false, true] {
            let slow = line(KEYS, leaks, true, || 0);
            assert!(slow.starts_with("dòng > a được "), "{slow}");
            let mut wrong = 0;
            let seeds = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(200u64);
            for seed in 1..seeds {
                let arrivals = |mut x: u64| {
                    move || {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        [0, 0, 1, 1, 2, 5][(x % 6) as usize]
                    }
                };
                let start = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                assert_eq!(line(KEYS, leaks, true, arrivals(start)), slow, "seed {seed}");
                wrong += usize::from(line(KEYS, leaks, false, arrivals(start)) != slow);
            }
            assert!(wrong as u64 > seeds / 2, "the order was hardly ever changed: {wrong}");
        }
    }

    #[test]
    fn a_word_from_before_is_erased_but_never_typed() {
        let mut pressed = Pressed::default();
        assert_eq!(pressed.edit(Some('f'), "\u{7f}ò").as_deref(), Some("\u{7f}\u{7f}òò\u{7f}"));
        for _ in 0..3 {
            pressed.erased();
        }
        for _ in 0..2 {
            assert_eq!(pressed.back(), None);
        }
        // Characters nobody remembers are gone: nothing is pressed for them.
        assert_eq!(pressed.back(), None);
        assert!(!pressed.busy());
    }
}

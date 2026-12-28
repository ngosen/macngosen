//! Typing in a terminal that gives an input method nothing to read. The
//! word before the caret is the one remembered from the keys typed, and a
//! rewrite is sent as erase characters followed by the new tail, as
//! wingosen does for consoles.

use crate::{Answer, Key};
use crate::reopen::{Reopen, retype};
use crate::screen::Screen;
use wingosen_typing::{ConsoleErase, ConsoleTail, LEAD_CHARS, RunKey, SlashRun, SymbolRun, Word, console_rewrite, is_word_char, raw_after_slash_on};

/// What the engine looks at before a word, and as much again for Backspace.
const MOST_LEAD: usize = 2 * LEAD_CHARS;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sent {
    /// The key goes to the terminal untouched.
    Pass,
    /// The key is swallowed and this text is handed to the terminal instead.
    Text(String),
}

#[derive(Default)]
pub struct Console {
    tail: ConsoleTail,
    /// The text before the word in `tail`, by which the engine tells an English sentence. A word
    /// joins it once the terminal said that nothing is hidden, so a password never does. Never
    /// written anywhere.
    lead: String,
    word: Word,
    reopen: Reopen,
    screen: Screen,
    /// The settings changes this terminal has taken up.
    settings_seen: u64,
    /// The keys of an abbreviation with a digit or a symbol, which the word ends at.
    symbols: SymbolRun,
    /// The keys since the last space: a word that starts with `/` is typed as it is.
    slash: SlashRun,
    /// What the line shows for those keys: the same, unless typing changed a letter.
    shown: String,
    /// The answer that kept the last key from rewriting its word.
    kept: Option<Answer>,
}

impl Console {
    pub fn new() -> Self {
        Self::default()
    }

    /// Anything the memory cannot follow: Enter, Tab, an arrow key, a
    /// shortcut, a click, the session starting again.
    pub fn forget(&mut self) {
        self.lead.clear();
        self.tail.reset();
        self.word.reset();
        self.reopen.forget();
        self.screen.forget();
        self.symbols.forget();
        self.slash.moved();
        self.shown.clear();
    }

    /// A key that typed `ch` past the composed words, or `\n` for Enter: only whether a word
    /// starts with `/` is followed on.
    pub fn passed(&mut self, ch: char) {
        let mut slash = self.slash.clone();
        slash.key(ch);
        self.forget();
        self.slash = slash;
    }

    /// Enter in a terminal: nothing is remembered, and a line starts.
    pub fn new_line(&mut self) {
        self.forget();
        self.slash.key('\n');
    }

    /// Enter in a terminal that takes text before the key: what to send so that an English word
    /// comes back as typed. The line is gone after it.
    pub fn end_line(&mut self, hides_input: impl FnOnce() -> Answer) -> Option<String> {
        let before = self.tail.word().to_owned();
        crate::settings::type_unicode(true);
        let known = !before.is_empty() && self.settings_seen == crate::settings::changes();
        let mut back = None;
        if known {
            crate::abbreviations_for(&mut self.word, Key::Enter, true);
            self.word.set_raw(self.slash.raw());
            self.word.sync_text(&format!("{}{before}", self.lead));
            if self.word.line_end_restores() && self.screen.hides().unwrap_or_else(hides_input) == Answer::No {
                back = Some(console_rewrite(&before, &self.word.end_line(), ConsoleErase::Del));
            }
        }
        self.new_line();
        back.filter(|text| !text.is_empty())
    }

    /// The lock key was tapped: the word stays as it is shown, and the next key starts a new one.
    pub fn lock(&mut self) {
        // The letters that only followed the word are not in the engine's yet.
        let word = format!("{}{}", self.lead, self.tail.word());
        self.word.sync_text(&word);
        self.word.lock();
        self.reopen.forget();
        self.symbols.forget();
        self.shown.clear();
    }

    /// Why the last key left its word alone although it would have changed it: hidden input, or
    /// terminals that could not be asked. For the log.
    pub fn kept(&self) -> Option<Answer> {
        self.kept
    }

    /// The line up to the caret as the terminal shows it after the last key; `None` when it
    /// could not be read.
    pub fn screen(&mut self, line: Option<&str>) {
        match line {
            Some(line) => self.screen.read(line, self.tail.word()),
            None => self.screen.forget(),
        }
    }

    /// Backspace, typed by the terminal.
    pub fn erased(&mut self) {
        let between = self.tail.word().is_empty();
        self.tail.back();
        if between {
            self.lead.pop();
            // What is before the caret now is a word typed again, or one more space.
            let keep = self.lead.strip_suffix(self.tail.word()).map_or(0, str::len);
            self.lead.truncate(keep);
        }
        self.reopen.erased();
        self.symbols.key(RunKey::Back, raw_after_slash_on());
        self.slash.back();
        self.shown.pop();
    }

    /// One key that types a character. `hides_input` is asked only when the
    /// key would rewrite the word or ends it: anything but a clear "no"
    /// forgets the word and passes the key.
    pub fn key(&mut self, ch: char, hides_input: impl FnOnce() -> Answer) -> Sent {
        crate::settings::type_unicode(false);
        self.quick(false);
        crate::abbreviations_for(&mut self.word, Key::Char(ch), false);
        self.typed(ch, hides_input)
    }

    /// One key of a word composed as marked text in an application that is composed
    /// everywhere. The input method writes the word end itself there and asks
    /// [`Console::take_back`] at the Backspace right after, so the word end may write a chat
    /// abbreviation out and take the store's changes.
    /// `plain_space`: a space typed without Shift, which may also drop extra keys, split a word
    /// and put hỏi and ngã right. Not the space that stands in for Enter or an arrow key.
    pub fn composed_key(&mut self, ch: char, plain_space: bool) -> Sent {
        crate::settings::type_unicode(false);
        self.quick(true);
        self.word.set_drop_tail(plain_space);
        self.word.set_fix_misspellings(crate::settings::fixes_misspellings());
        crate::abbreviations_for(&mut self.word, Key::Char(ch), false);
        self.typed(ch, || Answer::No)
    }

    /// What a word end may change, set before each key.
    fn quick(&mut self, on: bool) {
        let (options, store) = crate::settings::guess();
        self.word.set_guess(if on { store } else { None });
        // Mistyped words are fixed; marks are not guessed here. Each composed word is followed
        // alone, and marks guessed without the sentence came out wrong (measured in Chrome).
        self.word.set_guess_options(wingosen_typing::GuessOptions { marks: false, ..options });
        self.word.set_guess_writes(on);
        self.word.set_gives_back(on);
        self.word.set_drop_tail(false);
    }

    /// Whether [`Console::take_back`] may have something to bring back.
    pub fn can_take_back(&self) -> bool {
        self.word.can_take_back()
    }

    /// Backspace right after a composed word's end changed it, with the text before the
    /// caret: the UTF-16 units to remove there and the text to put in their place. The
    /// Backspace goes through after that edit (measured in Chrome: it erases a character even
    /// when an edit took the key) and erases the space written back for it. None when the
    /// text is not what the word end left.
    pub fn take_back(&mut self, before: &str) -> Option<(usize, String)> {
        let (chars, mut insert) = self.word.take_back(before)?;
        insert.push(' ');
        // The letters after what was brought back are not followed as a word.
        self.forget();
        Some((before.chars().rev().take(chars).map(char::len_utf16).sum(), insert))
    }

    /// `key` for a terminal, which shows Unicode only: a stored old charset is put aside.
    pub fn terminal_key(&mut self, ch: char, hides_input: impl FnOnce() -> Answer) -> Sent {
        crate::settings::type_unicode(true);
        self.quick(false);
        crate::abbreviations_for(&mut self.word, Key::Char(ch), true);
        self.typed(ch, hides_input)
    }

    fn typed(&mut self, ch: char, hides_input: impl FnOnce() -> Answer) -> Sent {
        // Asked at most once for a key.
        let mut hides = Some(hides_input);
        let screen = self.screen.hides();
        let mut hidden = move || screen.unwrap_or_else(|| hides.take().map_or(Answer::Unknown, |ask| ask()));
        self.kept = None;
        let run = self.symbols.key(if ch == ' ' { RunKey::Space } else { RunKey::Typed(ch) }, raw_after_slash_on());
        self.word.set_raw(self.slash.raw());
        self.slash.key(ch);
        if let Some(run) = run {
            // Only keys the line shows as typed: nothing can be read here to tell otherwise.
            let found = (self.shown == run)
                .then(|| wingosen_typing::symbol_candidates(&run).find_map(|k| wingosen_typing::symbol_text(k).map(|t| (k.chars().count(), t))))
                .flatten();
            if let Some((erase, text)) = found {
                self.lead.clear();
                self.tail.reset();
                self.word.reset();
                self.reopen.forget();
                self.shown.clear();
                let answer = hidden();
                if answer != Answer::No {
                    self.kept = Some(answer);
                    return Sent::Pass;
                }
                return Sent::Text(format!("{}{text} ", "\u{7f}".repeat(erase)));
            }
        }
        let sent = self.word_key(ch, &mut hidden);
        if self.symbols.is_empty() {
            self.shown.clear();
        } else {
            match &sent {
                Sent::Pass => self.shown.push(ch),
                Sent::Text(text) => {
                    for c in text.chars() {
                        if c == '\u{7f}' {
                            self.shown.pop();
                        } else {
                            self.shown.push(c);
                        }
                    }
                }
            }
        }
        sent
    }

    fn word_key(&mut self, ch: char, hides_input: &mut dyn FnMut() -> Answer) -> Sent {
        if self.settings_seen != crate::settings::changes() {
            // A word begun by the old rules is not followed any further.
            self.settings_seen = crate::settings::changes();
            self.word.reload();
            self.reopen.forget();
            self.lead.clear();
            self.tail.reset();
        }
        let before = self.tail.word().to_owned();
        self.word.sync_text(&format!("{}{before}", self.lead));
        let letter = is_word_char(ch) || self.word.composes_with(ch);
        let again = if letter { self.reopen.key(ch, &before) } else { None };
        let changes = if letter {
            again.is_some() || self.word.would_change(ch)
        } else {
            !before.is_empty() && self.word.is_word_end(ch) && self.word.end_changes(ch)
        };
        if !changes {
            if !letter {
                self.reopen.ended_as_typed(&before);
                if !before.is_empty() && hides_input() != Answer::No {
                    self.slash.moved();
                    self.lead.clear();
                    self.tail.reset();
                    self.word.reset();
                    return Sent::Pass;
                }
                self.follow(&format!("{before}{ch}"));
            }
            self.tail.push(ch);
            return Sent::Pass;
        }
        let answer = hides_input();
        if answer != Answer::No {
            self.kept = Some(answer);
            self.forget();
            return Sent::Pass;
        }
        let new = match again {
            Some(keys) => {
                self.word.reset();
                let Some(new) = retype(&mut self.word, &keys) else {
                    self.forget();
                    return Sent::Pass;
                };
                new
            }
            None => self.word.type_key(ch, &before).to_owned(),
        };
        if self.word.take_reach() > 0 {
            // A key moved back across a space: not offered here.
            self.forget();
            return Sent::Pass;
        }
        if letter {
            self.reopen.forget();
        } else {
            self.reopen.ended(&before, &new);
            self.follow(&new);
        }
        self.tail.replace_word(&new);
        Sent::Text(console_rewrite(&before, &new, ConsoleErase::Del))
    }

    /// `text`, a word and what ended it, is before the next word.
    fn follow(&mut self, text: &str) {
        self.lead.push_str(text);
        let extra = self.lead.chars().count().saturating_sub(MOST_LEAD);
        if let Some((cut, _)) = self.lead.char_indices().nth(extra) {
            self.lead.drain(..cut);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command line that understands DEL.
    #[derive(Default)]
    struct Line(String);

    impl Line {
        fn take(&mut self, text: &str) {
            for c in text.chars() {
                if c == '\u{7f}' {
                    self.0.pop();
                } else {
                    self.0.push(c);
                }
            }
        }
    }

    fn typed_with(keys: &str, hides: Answer) -> String {
        let (mut console, mut line) = (Console::new(), Line::default());
        for c in keys.chars() {
            match console.key(c, || hides) {
                Sent::Pass => line.take(c.encode_utf8(&mut [0; 4])),
                Sent::Text(text) => line.take(&text),
            }
        }
        line.0
    }

    #[test]
    fn telex_words() {
        assert_eq!(typed_with("echo xin chaof banj", Answer::No), "echo xin chào bạn");
        assert_eq!(typed_with("vieejt", Answer::No), "việt");
    }

    #[test]
    fn english_word_comes_back_at_its_end() {
        assert_eq!(typed_with("issue", Answer::No), "isue");
        assert_eq!(typed_with("issue ", Answer::No), "issue ");
    }

    #[test]
    fn rewrite_is_erase_characters_then_the_new_tail() {
        let mut console = Console::new();
        for c in "vie".chars() {
            assert_eq!(console.key(c, || Answer::No), Sent::Pass);
        }
        assert_eq!(console.key('e', || Answer::No), Sent::Text("\u{7f}ê".to_owned()));
    }

    #[test]
    fn hidden_input_is_never_rewritten() {
        for hides in [Answer::Yes, Answer::Unknown] {
            assert_eq!(typed_with("banj as dd", hides), "banj as dd");
        }
    }

    #[test]
    fn what_kept_a_word_plain_is_told_until_the_next_key() {
        for hides in [Answer::Yes, Answer::Unknown] {
            let mut console = Console::new();
            console.key('a', || hides);
            assert_eq!(console.kept(), None);
            console.key('s', || hides);
            assert_eq!(console.kept(), Some(hides));
            console.key('a', || hides);
            assert_eq!(console.kept(), None);
        }
    }

    #[test]
    fn terminal_is_asked_once_a_word_and_not_for_keys_that_only_append() {
        let mut console = Console::new();
        let mut asked = 0;
        for c in "ab  12, ab".chars() {
            let sent = console.key(c, || {
                asked += 1;
                Answer::No
            });
            assert_eq!(sent, Sent::Pass);
        }
        assert_eq!(asked, 1);
    }

    #[test]
    fn backspace_into_the_word_before_takes_it_out_of_the_sentence() {
        let mut console = Console::new();
        for c in "I think it".chars() {
            console.key(c, || Answer::No);
        }
        assert_eq!((console.lead.as_str(), console.tail.word()), ("I think ", "it"));
        for _ in 0..4 {
            console.erased();
        }
        assert_eq!((console.lead.as_str(), console.tail.word()), ("I ", "thin"));
        console.forget();
        assert_eq!(console.lead, "");
    }

    #[test]
    fn backspace_shortens_the_remembered_word() {
        let (mut console, mut line) = (Console::new(), Line::default());
        for c in "vieet".chars() {
            match console.key(c, || Answer::No) {
                Sent::Pass => line.take(c.encode_utf8(&mut [0; 4])),
                Sent::Text(text) => line.take(&text),
            }
        }
        assert_eq!(line.0, "viêt");
        for _ in 0..2 {
            console.erased();
            line.0.pop();
        }
        for c in "eejt".chars() {
            match console.key(c, || Answer::No) {
                Sent::Pass => line.take(c.encode_utf8(&mut [0; 4])),
                Sent::Text(text) => line.take(&text),
            }
        }
        assert_eq!(line.0, "việt");
    }

    #[test]
    fn forgotten_word_is_not_rewritten() {
        let (mut console, mut line) = (Console::new(), Line::default());
        console.key('a', || Answer::No);
        line.take("a");
        // Tab completed the word to something the memory does not hold.
        console.forget();
        line.0 = "about".to_owned();
        assert_eq!(console.key('s', || Answer::No), Sent::Pass);
    }

    /// Types `keys`, `<` being Backspace.
    fn typed_with_backspace(keys: &str) -> String {
        let (mut console, mut line) = (Console::new(), Line::default());
        for c in keys.chars() {
            if c == '<' {
                console.erased();
                line.0.pop();
                continue;
            }
            match console.key(c, || Answer::No) {
                Sent::Pass => line.take(c.encode_utf8(&mut [0; 4])),
                Sent::Text(text) => line.take(&text),
            }
        }
        line.0
    }

    #[test]
    fn word_given_back_as_keys_takes_its_mark_after_backspace() {
        for (keys, shown) in [
            ("vieet <j", "việt"),
            ("moot <j", "một"),
            ("vieet, <j", "vieet,j"),
            ("vieet,<j", "việt"),
            ("vieet < <j", "việt"),
            ("vieet <<tj", "việt"),
            ("vieet <<<etj hai", "việt hai"),
            ("vieet <j ", "việt "),
        ] {
            assert_eq!(typed_with_backspace(keys), shown, "{keys}");
        }
    }

    #[test]
    fn english_word_reopened_stays_english() {
        for (keys, shown) in [("issue <s", "issues"), ("issue <s ", "issues "), ("googl <e ", "google "), ("vieet <x ", "vieetx ")] {
            assert_eq!(typed_with_backspace(keys), shown, "{keys}");
        }
    }

    #[test]
    fn reopened_word_is_left_alone_when_input_is_hidden_or_forgotten() {
        for forget in [false, true] {
            let mut console = Console::new();
            for c in "vieet ".chars() {
                console.key(c, || Answer::No);
            }
            console.erased();
            if forget {
                console.forget();
            }
            assert_eq!(console.key('j', || Answer::Yes), Sent::Pass);
            assert_eq!(console.key('j', || Answer::No), Sent::Pass);
        }
    }

    #[test]
    fn screen_decides_before_the_terminals_do() {
        let typed = |start: &str, shows: bool, hides: Answer| {
            let mut console = Console::new();
            console.screen(Some(start));
            console.key('a', || hides);
            console.screen(Some(&if shows { format!("{start}a") } else { start.to_owned() }));
            console.key('s', || hides)
        };
        // Another tab waits for a password; this one shows what is typed.
        assert_eq!(typed("$ ", true, Answer::Yes), Sent::Text("\u{7f}á".to_owned()));
        // A remote machine asks: no terminal here hides anything.
        assert_eq!(typed("me@host's password: ", false, Answer::No), Sent::Pass);
        assert_eq!(typed("$ ", false, Answer::Yes), Sent::Pass);
        assert_eq!(typed("$ ", false, Answer::No), Sent::Text("\u{7f}á".to_owned()));
    }

    #[test]
    fn enter_ends_what_the_screen_said() {
        let mut console = Console::new();
        console.screen(Some("$ "));
        console.key('a', || Answer::No);
        console.screen(Some("$ a"));
        console.forget();
        console.key('a', || Answer::Yes);
        assert_eq!(console.key('s', || Answer::Yes), Sent::Pass);
    }
}

//! Decides, key by key, whether the word before the caret may be rewritten
//! in place, and checks afterwards that the field took the rewrite.
//!
//! Nothing here touches macOS: the shell reads the field and passes what it
//! read as a [`Reading`].

pub mod bar;
mod behind;
pub mod bundle;
pub mod docs;
pub mod console;
pub mod electron;
pub mod standin;
pub mod ffi;
pub mod memory;
pub mod plain;
pub mod pressed;
mod reopen;
mod screen;
pub mod several;
pub mod settings;
mod switch;
pub mod tty;

use behind::{Behind, Caught};
use wingosen_typing::{RunKey, SlashRun, SymbolRun, CapitalKey, Capitalizer, LEAD_CHARS, QuickEdit, QuickPunct, Word, start_of_line, is_word_char, joins_word, raw_after_slash_on, suffix_edit, trailing_word};

/// An answer the shell got from the system. `Unknown` covers a failed call,
/// a missing permission and a value it does not understand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Yes,
    No,
    Unknown,
}

/// A word changed around the caret, which stays between the two parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InWord {
    /// How much of the word before and after the caret is replaced.
    pub before_utf16: usize,
    pub after_utf16: usize,
    /// What replaces them.
    pub before: String,
    pub after: String,
}

/// What the shell read from the field for one key.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    /// Secure Input is on, for any process.
    pub secure_input: Answer,
    /// The field is a password field.
    pub password: Answer,
    /// The field says it replaces text by range.
    pub document_access: Answer,
    /// Caret position and selection length in UTF-16 units, `None` when the
    /// field gives no position.
    pub selection: Option<(u64, u64)>,
    /// The text ending at the caret, `None` when it cannot be read or what
    /// the field returned does not end at the caret.
    pub before: Option<&'a str>,
    /// The character after the caret: `None` when it cannot be read,
    /// `Some(None)` at the end of the text.
    pub after: Option<Option<char>>,
    /// The application is known to describe its text wrongly.
    pub distrusted: bool,
    /// The application is a terminal: a password prompt there ends, and the
    /// line after it is an ordinary one.
    pub terminal: bool,
    /// A terminal of the application hides what is typed. `No` outside
    /// terminals.
    pub hidden_input: Answer,
    /// A browser measured to answer the question about the character after
    /// the caret whenever there is one: no answer there means the end of
    /// the text.
    pub browser: bool,
    /// An application whose answers lag behind its text. Only a word typed
    /// under this crate's eyes is edited, and only while the answers agree
    /// with it.
    pub lagging: bool,
    /// No key went through this session for a while. A lagging
    /// application renews its answers only when a key goes through, so the
    /// answer to this key may describe text a click or the page has since
    /// changed.
    pub idle: bool,
    /// After an edit the application answers with the text as it was
    /// until a key goes through to it. While it does, the edit's own
    /// result stands in for the answer.
    pub keeps_old_answer: bool,
    /// The box is a browser's address bar, where no page changes the text
    /// between two keys.
    pub address_bar: bool,
    /// Shift is down. A space typed with it leaves the word as typed.
    pub shift: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Char(char),
    Enter,
}

/// A rewrite of the text right before the caret.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edit {
    /// UTF-16 units to replace, counted back from the caret.
    pub delete_utf16: usize,
    /// UTF-16 units to replace after the caret as well: a selected suggestion.
    pub delete_after_utf16: usize,
    pub insert: String,
    /// UTF-16 units to read back before the new caret for [`Field::written`].
    pub read_back_utf16: usize,
    /// The key still goes to the application after the edit (Enter).
    pub pass_key: bool,
}

/// A text of several lines to write over the end of the text before the caret.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Template {
    /// UTF-16 units to replace, counted back from the caret.
    pub delete_utf16: usize,
    pub lines: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The key goes to the application untouched.
    Pass,
    /// The shell makes the edit, reads back and calls [`Field::written`].
    Replace(Edit),
}

/// What [`Field::written`] found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Written {
    Confirmed,
    /// The text is as it was before the edit: the application may still
    /// show it. The shell reads again a little later and calls
    /// [`Field::settle`].
    Late,
    /// The field shows something else, or cannot be read. Banned.
    Unconfirmed,
}

struct Pending {
    expect: String,
    caret: u64,
    /// The text and caret before the edit.
    was: String,
    was_caret: u64,
    /// The first read-back found the text as it was.
    late: bool,
    /// Which edit of the session this is: a timer set for an earlier edit
    /// must not judge this one.
    serial: u64,
    /// Made in an application whose answers lag: a read without a key in
    /// between proves nothing there.
    lagging: bool,
    /// The word a line end replaces: typed into the engine once written.
    line_end: Option<String>,
}

impl Pending {
    /// Whether a read shows the edit made, for a line end also with the line it began: the
    /// Enter goes to the application after the edit.
    fn shown(&self, read_back: Option<&str>, caret: Option<u64>) -> bool {
        let (Some(back), Some(caret)) = (read_back, caret) else { return false };
        if caret == self.caret {
            return back == self.expect;
        }
        self.line_end.is_some()
            && caret == self.caret + 1
            && back.encode_utf16().count() == self.expect.encode_utf16().count()
            && back.strip_suffix('\n').is_some_and(|line| self.expect.ends_with(line))
    }
}

/// The word of a lagging application as it was before Backspace, which takes away a suggestion
/// first and a letter only when there is none.
struct Erased {
    typed: String,
    keys: String,
    owed: bool,
    caret: u64,
    times: usize,
}

/// One input session: the word being typed and whether rewriting is banned.
pub struct Field {
    word: Word,
    reopen: reopen::Reopen,
    /// A password field was seen. Lifts in a terminal when the prompt ends.
    password_ban: bool,
    /// An edit could not be confirmed. Lifts only with a new session.
    edit_ban: bool,
    pending: Option<Pending>,
    refusal: Option<Refusal>,
    /// For a lagging application: the word typed since its start, as the
    /// keys and edits of this session leave it.
    typed: String,
    /// For a lagging application: the word at the caret is not one this
    /// session saw from its start. Nothing is edited until the next word.
    unknown_word: bool,
    /// For a lagging application, after a key that followed a pause: the
    /// word as it is if the text was changed during the pause, the key
    /// being its first letter. The next answer tells which holds.
    fresh_start: Option<String>,
    /// The word was kept as shown right after that letter.
    kept_start: bool,
    /// Where the caret was at the last key, with nothing selected and no pause before it.
    last_caret: Option<u64>,
    edits: u64,
    /// For a lagging application: a key went by that may have moved the
    /// caret to other text, so the next answer may be old, as after a
    /// pause.
    may_be_old: bool,
    /// For a lagging application: the word the last key ended, for a
    /// Backspace that takes that key back.
    ended: Option<String>,
    /// An edit was built on another edit's result while the application
    /// still gave its old answer: nothing has shown yet that either landed.
    unverified: bool,
    /// For a lagging application: the keys of the word, whole from its
    /// first one. `None` when a key of it was not followed.
    keys: Option<String>,
    /// A key of the word met a selection and was typed as it is: the text
    /// is no longer what the keys make.
    owed: bool,
    /// Where the caret is at the next key if nothing but the keys moved it.
    next_caret: Option<u64>,
    /// What Backspace may have left untouched, until the next answer tells.
    erased: Option<Erased>,
    /// The word was worked out from its keys once, in an address bar: the
    /// keys go on deciding it to its end.
    in_bar: bool,
    /// The last key, when it may be the first of two spaces or two hyphens.
    quick: QuickPunct,
    /// Follows the keys for the capital that starts a sentence or a line.
    capital: Capitalizer,
    /// Follows the keys of an abbreviation with a digit or a symbol, which the words' engine
    /// ends at each of them.
    symbols: SymbolRun,
    /// Follows Ctrl and Shift for the tap that keeps a word as shown.
    tap: wingosen_typing::ModifierTap,
    /// Where the caret is after that key: a second one anywhere else is no pair.
    quick_caret: Option<u64>,
    /// The engine after the keys of an owed word, and the word they make,
    /// for the one decision that follows.
    catching: Option<(Word, String)>,
    /// What the application may have yet to show.
    behind: Option<Behind>,
    /// Where an application keeps its old answer: that answer and its caret, while the edit made
    /// since has not been seen.
    unseen: Option<(String, u64)>,
    /// The last keys that went through, one after the other with nothing in between.
    recent: String,
    /// The text since the last space: a word that starts with `/` is typed as it is.
    slash: SlashRun,
    /// The caret was put where it is, and nothing was typed since.
    placed: bool,
    /// The word a tone key just changed around the caret, and the caret.
    retoned: Option<(wingosen_typing::Retoned, u64)>,
    /// The settings changes this field has taken up.
    settings_seen: u64,
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

impl Field {
    pub fn new() -> Self {
        Self {
            word: Word::new(),
            reopen: reopen::Reopen::default(),
            settings_seen: settings::changes(),
            password_ban: false,
            edit_ban: false,
            pending: None,
            refusal: None,
            typed: String::new(),
            unknown_word: false,
            fresh_start: None,
            kept_start: false,
            last_caret: None,
            edits: 0,
            may_be_old: false,
            ended: None,
            unverified: false,
            keys: Some(String::new()),
            owed: false,
            next_caret: None,
            erased: None,
            in_bar: false,
            quick: QuickPunct::default(),
            capital: Capitalizer::default(),
            symbols: SymbolRun::default(),
            tap: wingosen_typing::ModifierTap::new(),
            quick_caret: None,
            catching: None,
            behind: None,
            unseen: None,
            recent: String::new(),
            slash: SlashRun::default(),
            placed: false,
            retoned: None,
        }
    }

    /// Whether the word at the caret starts with `/`. Asked of the text, which also tells after a
    /// click; the keys tell only where the text read is shorter than the word.
    fn after_slash(&mut self, text: &str, caret: u64) -> bool {
        self.slash.read(text, caret == text.encode_utf16().count() as u64);
        self.slash.raw()
    }

    /// The keys of the word are no longer known.
    fn drop_keys(&mut self) {
        self.keys = None;
        self.owed = false;
        self.next_caret = None;
        self.in_bar = false;
    }

    /// A word starts: its keys are followed from the first one.
    fn new_keys(&mut self, first: &str) {
        self.keys = Some(first.to_owned());
        self.owed = false;
        self.next_caret = None;
        self.in_bar = false;
    }

    /// The engine as the keys of the word leave it, and the word they make.
    fn replay(keys: &str) -> Option<(Word, String)> {
        let mut word = Word::new();
        let mut shown = String::new();
        for key in keys.chars() {
            shown = word.type_key(key, &shown).to_owned();
            if word.take_reach() > 0 {
                return None;
            }
        }
        Some((word, shown))
    }

    /// The session was activated: the only thing that lifts a ban.
    pub fn activated(&mut self) {
        self.password_ban = false;
        self.edit_ban = false;
        self.pending = None;
        self.stop_following();
        self.reopen.forget();
        self.erased = None;
        self.word.reset();
        self.typed.clear();
        self.unknown_word = false;
        self.ended = None;
        self.fresh_start = None;
        self.may_be_old = false;
        self.unverified = false;
        self.new_keys("");
    }

    /// The caret may have moved without a key this crate saw.
    pub fn moved(&mut self) {
        self.placed = true;
        self.retoned = None;
        self.symbols.forget();
        self.slash.moved();
        self.quick.forget();
        self.capital.forget();
        self.quick_caret = None;
        self.pending = None;
        self.stop_following();
        self.word.moved();
        self.reopen.forget();
        self.erased = None;
        self.typed.clear();
        self.unknown_word = true;
        self.may_be_old = true;
        self.ended = None;
        // A first letter remembered is no longer the one before the caret.
        self.fresh_start = None;
        self.drop_keys();
    }

    /// The shell saw a password signal between keys: a field can be a
    /// password field while keys do not reach the input method at all.
    pub fn password_seen(&mut self) {
        self.pending = None;
        self.stop_following();
        self.password_ban = true;
        self.slash.moved();
        self.reopen.forget();
        self.erased = None;
        self.word.reset();
        self.drop_keys();
    }

    /// Whether [`Field::take_back`] may have something to bring back: asked before the text is read
    /// for a Backspace.
    pub fn can_take_back(&self) -> bool {
        self.word.can_take_back()
    }

    /// Backspace right after a word end that wrote an abbreviation out: the edit that brings the
    /// abbreviation back. None when there is nothing to bring back or the text is not what that
    /// word end left; the Backspace then erases as usual ([`Field::erased`]).
    pub fn take_back(&mut self, reading: &Reading) -> Option<Edit> {
        if !self.word.can_take_back() || reading.terminal {
            return None;
        }
        let (text, caret) = self.may_edit(reading, false).ok()?;
        // Where the answer is still the one from before the word end, that edit's own result
        // stands in for it. Any other text that does not end as the word end left it brings
        // nothing back.
        let stood_in = self.pending.as_ref().filter(|p| {
            reading.lagging && p.late && caret == p.was_caret && (p.was.ends_with(text) || text.ends_with(p.was.as_str()))
        });
        let (owned, caret) = stood_in.map_or((None, caret), |p| (Some(p.expect.clone()), p.caret));
        let text = owned.as_deref().unwrap_or(text);
        let (del_chars, mut insert) = self.word.take_back(text)?;
        self.stop_following();
        // Measured in Chrome: the Backspace erases a character there even when the edit took
        // the key. So the key goes through after the edit, and erases the space written back
        // for it.
        let through = reading.lagging;
        if through {
            insert.push(' ');
        }
        if reading.lagging {
            // The letters after an abbreviation brought back are not followed as a word.
            self.drop_keys();
            self.typed.clear();
            self.unknown_word = true;
        }
        let delete_utf16: usize = text.chars().rev().take(del_chars).map(char::len_utf16).sum();
        let kept = &text[..text.len() - text.chars().rev().take(del_chars).map(char::len_utf8).sum::<usize>()];
        let expect = format!("{kept}{insert}");
        let grown = insert.encode_utf16().count() as u64;
        self.edits += 1;
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: reading.lagging,
            expect: expect.clone(),
            caret: caret - delete_utf16 as u64 + grown,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end: None,
        });
        Some(Edit { delete_utf16, delete_after_utf16: 0, insert, read_back_utf16: expect.encode_utf16().count(), pass_key: through })
    }

    /// The application erased a character (Backspace). The next read shows
    /// the shorter word; an edit still pending can no longer be checked
    /// against the text it should have left.
    pub fn erased(&mut self) {
        self.retoned = None;
        self.symbols.key(RunKey::Back, raw_after_slash_on());
        self.slash.back();
        self.capital.key(CapitalKey::Other, settings::capitals());
        self.pending = None;
        self.stop_following();
        self.reopen.erased();
        self.erased = match (self.erased.take(), self.keys.as_ref(), self.next_caret) {
            (Some(erased), ..) => Some(Erased { times: erased.times + 1, ..erased }),
            (None, Some(keys), Some(caret)) if !self.typed.is_empty() => {
                Some(Erased { typed: self.typed.clone(), keys: keys.clone(), owed: self.owed, caret, times: 1 })
            }
            _ => None,
        };
        // One character on screen can be several keys.
        self.drop_keys();
        if self.typed.pop().is_none() {
            match self.ended.take() {
                Some(word) => {
                    self.typed = word;
                    // The Backspace renews the answer: it no longer stands on an earlier edit.
                    self.unverified = false;
                }
                // Erased into text this session did not type. The key
                // after it may start a word, as after a pause: the next
                // answer tells.
                None => {
                    self.unknown_word = true;
                    self.may_be_old = true;
                }
            }
        }
    }

    pub fn banned(&self) -> bool {
        self.password_ban || self.edit_ban
    }

    /// Decides what one key does. Asked afresh for every key: only a ban is
    /// remembered.
    pub fn key(&mut self, key: Key, reading: &Reading) -> Outcome {
        settings::type_unicode(reading.terminal);
        if self.settings_seen != settings::changes() {
            // A word begun by the old rules is not followed any further.
            self.settings_seen = settings::changes();
            self.word.reload();
            self.moved();
        }
        self.placed = false;
        self.retoned = None;
        // A key typed while a modifier is held makes its release no tap.
        self.tap.down(wingosen_typing::TapKey::Other, 0);
        let mut outcome = match self.behind_key(key, reading) {
            Some(outcome) => outcome,
            None => {
                let stood_in = self.stood_in(reading).map(|p| (p.expect.clone(), p.caret, (p.was.clone(), p.was_caret)));
                let outcome = self.shown_key(key, reading);
                self.unseen = None;
                match (stood_in, &outcome, key) {
                    (Some((expect, caret, was)), Outcome::Pass, Key::Char(ch)) if self.refusal.is_none() => {
                        self.behind = Some(Behind::new(&expect, caret, Some(ch)));
                        self.unseen = Some(was);
                    }
                    _ => self.follow(key, &outcome, reading),
                }
                outcome
            }
        };
        match key {
            Key::Char(ch) => self.slash.key(ch),
            Key::Enter => self.slash.moved(),
        }
        match (key, &outcome) {
            (Key::Char(ch), Outcome::Pass) => {
                self.recent.push(ch);
                if self.recent.chars().count() > 64 {
                    self.recent.remove(0);
                }
            }
            _ => self.recent.clear(),
        }
        self.shorten_read_back(&mut outcome);
        outcome
    }

    fn stop_following(&mut self) {
        self.behind = None;
        self.unseen = None;
        self.recent.clear();
    }

    /// The edit an application still describes the text without, as it does until a key goes
    /// through: the edit's own result stands in for the answer.
    fn stood_in(&self, reading: &Reading) -> Option<&Pending> {
        self.pending.as_ref().filter(|p| {
            reading.keeps_old_answer
                && p.late
                && reading.selection == Some((p.was_caret, 0))
                && reading.before.is_some_and(|b| p.was.ends_with(b) || b.ends_with(&p.was))
        })
    }

    /// Remembers how the text is once the application shows this key.
    fn follow(&mut self, key: Key, outcome: &Outcome, reading: &Reading) {
        self.behind = match (outcome, key, reading.before, reading.selection) {
            (Outcome::Replace(edit), ..) if !edit.pass_key => self.pending.as_ref().map(|p| Behind::new(&p.expect, p.caret, None)),
            (Outcome::Pass, Key::Char(ch), Some(before), Some((caret, 0))) if self.refusal.is_none() => {
                Some(Behind::new(before, caret, Some(ch)))
            }
            (Outcome::Pass, Key::Char(ch), Some(before), Some((caret, 0)))
                if reading.lagging
                    && !reading.address_bar
                    && matches!(self.refusal, Some(Refusal::Mismatch | Refusal::InsideWord)) =>
            {
                if reading.idle { Behind::starting(before, caret, ch) } else { Behind::find(before, caret, &self.recent, ch) }
            }
            _ => None,
        };
    }

    /// A browser gives no answer longer than it hands out: an edit is judged by its end.
    fn shorten_read_back(&mut self, outcome: &mut Outcome) {
        let (Outcome::Replace(edit), Some(pending)) = (outcome, self.pending.as_mut()) else { return };
        let mut over = edit.read_back_utf16.saturating_sub(READ_UTF16);
        if over == 0 {
            return;
        }
        let cut = pending.expect.char_indices().find(|(_, c)| {
            let here = over == 0;
            over = over.saturating_sub(c.len_utf16());
            here
        });
        pending.expect.drain(..cut.map_or(0, |(at, _)| at));
        edit.read_back_utf16 = pending.expect.encode_utf16().count();
    }

    /// A key typed while the application has keys or an edit to show, or the first one after it
    /// caught up. None: the text is up to date, the key is decided as usual.
    fn behind_key(&mut self, key: Key, reading: &Reading) -> Option<Outcome> {
        let behind = self.behind.as_ref()?;
        // An edit is placed by the caret the application names. Where the one before moved it, the
        // key waits: measured in VS Code, the place is taken in the text as it is.
        if !behind.missed() && self.stood_in(reading).is_some_and(|p| p.caret == p.was_caret) {
            return None;
        }
        let open = [reading.secure_input, reading.password, reading.hidden_input].iter().all(|&a| a == Answer::No);
        // After a pause nothing is still on its way, and a lagging answer may be of other text.
        let over = reading.idle && (reading.lagging || !behind.missed());
        let (Some(before), Some((caret, 0)), false, false, true) = (reading.before, reading.selection, over, reading.address_bar, open)
        else {
            self.stop_following();
            return None;
        };
        let waits = match behind.shows(before, caret) {
            Some(all) => !all,
            None => {
                self.unseen.as_ref().is_some_and(|(was, at)| behind.without_edit(was, *at, before, caret))
                    || self.pending.as_ref().is_some_and(|p| {
                        p.late && (!reading.lagging || behind.without_edit(&p.was, p.was_caret, before, caret))
                    })
            }
        };
        if waits {
            return self.wait(key, reading);
        }
        if !behind.missed() || behind.shows(before, caret).is_none() {
            return None;
        }
        self.catch_up_late(key, reading)
    }

    /// The key goes through as typed; what it makes is written once the text shows it.
    fn wait(&mut self, key: Key, reading: &Reading) -> Option<Outcome> {
        self.forget_pairs();
        self.ended = None;
        self.fresh_start = None;
        match key {
            Key::Char(ch) => {
                if let Some(behind) = self.behind.as_mut() {
                    behind.miss(ch);
                }
            }
            Key::Enter => {
                // The line may be gone before the edit shows: nothing is judged by it any more.
                self.behind = None;
                self.unseen = None;
                self.pending = None;
                if reading.lagging {
                    return None;
                }
                self.word.reset();
            }
        }
        self.reopen.forget();
        self.refusal = Some(Refusal::EditPending);
        Some(Outcome::Pass)
    }

    fn forget_pairs(&mut self) {
        self.symbols.forget();
        self.quick.forget();
        self.capital.forget();
        self.quick_caret = None;
    }

    /// The text shows every key again: writes what the keys that went through undecided make.
    fn catch_up_late(&mut self, key: Key, reading: &Reading) -> Option<Outcome> {
        let behind = self.behind.take()?;
        self.unseen = None;
        if let Some(pending) = self.pending.take_if(|p| p.late) {
            self.confirm(pending);
        }
        let (text, caret) = self.may_edit(reading, false).ok()?;
        self.offer_guesses(reading);
        let ch = if let Key::Char(ch) = key { Some(ch) } else { None };
        let caught = behind.catch_up(&mut self.word, ch, self.slash.raw()).filter(|c| text.ends_with(&c.have));
        let Some(Caught { have, want, word }) = caught else {
            self.word.reset();
            return None;
        };
        // The first key after a pause was followed, and `wait` forgets a run that missed one.
        let followed = !self.symbols.is_empty();
        let symbols = std::mem::take(&mut self.symbols);
        self.forget_pairs();
        if followed {
            self.symbols = symbols;
            self.symbol_run(key, reading);
        }
        self.reopen.forget();
        self.refusal = None;
        if reading.lagging {
            self.typed.clone_from(&word);
            self.unknown_word = false;
            self.unverified = false;
            self.ended = None;
            if word.is_empty() { self.new_keys("") } else { self.drop_keys() }
        }
        let typed = ch.map_or_else(|| have.clone(), |ch| format!("{have}{ch}"));
        if want == typed {
            if ch.is_none() {
                // Enter: the line end decides as usual.
                return None;
            }
            self.behind = Some(Behind::new(text, caret, ch));
            return Some(Outcome::Pass);
        }
        let (del_chars, insert) = suffix_edit(&have, &want);
        let gone: String = have.chars().skip(have.chars().count() - del_chars).collect();
        let delete_utf16 = gone.encode_utf16().count();
        let expect = format!("{}{insert}", &text[..text.len() - gone.len()]);
        let edit = Edit {
            delete_utf16,
            delete_after_utf16: 0,
            insert: insert.to_owned(),
            read_back_utf16: expect.encode_utf16().count(),
            pass_key: ch.is_none(),
        };
        self.edits += 1;
        let after = caret - delete_utf16 as u64 + insert.encode_utf16().count() as u64;
        self.behind = ch.map(|_| Behind::new(&expect, after, None));
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: reading.lagging,
            expect,
            caret: after,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end: ch.is_none().then_some(word),
        });
        Some(Outcome::Replace(edit))
    }

    /// The store changes a word only where the change is written over it and Backspace
    /// right after can take it back. Decided at each key: taking the store away, even for
    /// a moment, ends the sentence it guesses.
    fn offer_guesses(&mut self, reading: &Reading) {
        let (options, store) = settings::guess();
        let here = !reading.terminal && !reading.address_bar;
        self.word.set_guess(if here { store } else { None });
        self.word.set_guess_options(options);
        self.word.set_guess_writes(here);
        // A key typed on the wrong side of a space changes the word before it, too: only where
        // the text is read as it is.
        let moves = here && !reading.lagging;
        self.word.set_moves(moves, moves);
    }

    fn shown_key(&mut self, key: Key, reading: &Reading) -> Outcome {
        if let (Some(text), Some((caret, _))) = (reading.before, reading.selection) {
            self.after_slash(text, caret);
        }
        if let Some(outcome) = self.symbol_run(key, reading).and_then(|run| self.symbol_edit(&run, key, reading)) {
            if matches!(key, Key::Char(ch) if ch != ' ') {
                // The punctuation written may end a sentence, or be the first of a pair.
                self.capital_key(key, reading);
                self.quick_pair(key, reading);
                self.quick_caret = self.pending.as_ref().map(|p| p.caret);
            } else {
                self.quick.forget();
                self.capital.forget();
                self.quick_caret = None;
            }
            return outcome;
        }
        let capital = self.capital_key(key, reading);
        let pair = self.quick_pair(key, reading);
        if let Some(outcome) = pair.and_then(|edit| self.quick_edit(edit, reading)) {
            // The period was typed for the user: the next letter starts a sentence.
            self.capital.sentence_ended(settings::capitals());
            return outcome;
        }
        if pair.is_some() {
            // Not the second of a pair after all: it may be the first of one.
            self.quick_pair(key, reading);
        }
        let outcome = match capital {
            Some(letter) if reading.lagging => self.capital_typed(letter, key, reading),
            Some(letter) => self.capital_edit(letter, reading).unwrap_or_else(|| self.typed_key(key, reading)),
            None => self.typed_key(key, reading),
        };
        let caret = reading.selection.filter(|s| s.1 == 0).map(|s| s.0);
        self.quick_caret = match &outcome {
            Outcome::Pass => caret.map(|at| at + 1),
            Outcome::Replace(_) => self.pending.as_ref().map(|p| p.caret),
        };
        outcome
    }

    /// A modifier went down or up, or (`Other`, down) a key or click came that this crate does
    /// not otherwise see. True when this completes a tap of the lock key alone: then either
    /// [`Field::lock_tap`] or [`Field::lock`] is due.
    pub fn modifier(&mut self, key: wingosen_typing::TapKey, down: bool, now_ms: u64) -> bool {
        if down {
            self.tap.down(key, now_ms);
            return false;
        }
        matches!(self.tap.up(key, now_ms), wingosen_typing::Tap::Single(tapped) if settings::lock_key() == Some(tapped))
    }

    /// Keeps the word as it is shown: ending it changes nothing, and the next key starts a new
    /// word after it.
    pub fn lock(&mut self) {
        // The letters that only followed the word are not in the engine's yet.
        if let Some(text) = self.behind.as_mut().map(Behind::keep) {
            self.word.sync_text(&text);
        }
        self.word.lock();
        self.kept_start = self.fresh_start.is_some();
    }

    /// A tap of the lock key where the field can be read: the first keeps the word, each further
    /// one at the same place swaps it between its marks and the keys typed. Where the answer may
    /// be behind the text the word is only kept.
    pub fn lock_tap(&mut self, reading: &Reading) -> Outcome {
        // The text and the caret are where the last key left them: not the same word elsewhere.
        let shown = |b: &Behind| reading.before.zip(reading.selection).is_some_and(|(text, (caret, _))| b.shows(text, caret) == Some(true));
        let current = !reading.lagging
            && self.pending.is_none()
            && self.settings_seen == settings::changes()
            && self.behind.as_ref().is_some_and(|b| !b.missed() && shown(b));
        let read = if current { self.may_edit(reading, false).ok() } else { None };
        let Some((text, caret)) = read else {
            self.lock();
            return Outcome::Pass;
        };
        settings::type_unicode(reading.terminal);
        let raw = self.after_slash(text, caret);
        self.word.set_raw(raw);
        self.word.sync_text(text);
        if !text.chars().next_back().is_some_and(is_word_char) {
            return Outcome::Pass;
        }
        self.symbols.forget();
        self.reopen.forget();
        let Some((del_chars, insert)) = self.word.tap_lock() else { return Outcome::Pass };
        let kept = &text[..text.len() - text.chars().rev().take(del_chars).map(char::len_utf8).sum::<usize>()];
        let delete_utf16 = text[kept.len()..].encode_utf16().count();
        let expect = format!("{kept}{insert}");
        let after = caret - delete_utf16 as u64 + insert.encode_utf16().count() as u64;
        let edit = Edit { delete_utf16, delete_after_utf16: 0, insert, read_back_utf16: expect.encode_utf16().count(), pass_key: false };
        self.stop_following();
        self.behind = Some(Behind::new(&expect, after, None));
        self.quick_caret = None;
        self.edits += 1;
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: false,
            expect,
            caret: after,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end: None,
        });
        let mut outcome = Outcome::Replace(edit);
        self.shorten_read_back(&mut outcome);
        outcome
    }

    /// A key typed with the caret inside a word: what is before and after the caret when the key
    /// is a tone of that word (`nh|anh` and `s`), or the same key again, which takes the tone back
    /// and is typed. `after` is the text from the caret to the end of the word at least. Only
    /// where the caret was put there; typed on at the same spot, a letter is meant. None leaves
    /// the key to [`Field::key`].
    pub fn in_word(&mut self, ch: char, reading: &Reading, after: &str, clicked: bool) -> Option<InWord> {
        let last = self.retoned.take().filter(|(_, at)| !clicked && reading.selection == Some((*at, 0)));
        if !(self.placed || clicked) || reading.terminal || reading.address_bar || reading.keeps_old_answer {
            return None;
        }
        if self.pending.is_some() || self.settings_seen != settings::changes() {
            return None;
        }
        settings::type_unicode(false);
        // That a letter follows is what is wanted here.
        let (text, caret) = self.may_edit(&Reading { after: Some(None), ..*reading }, false).ok()?;
        if self.after_slash(text, caret) {
            return None;
        }
        let around = wingosen_typing::retone_around(text, after, ch, last.as_ref().map(|(word, _)| word))?;
        let cut = around.new.char_indices().nth(around.caret).map_or(around.new.len(), |(at, _)| at);
        let units = |text: &str| text.encode_utf16().count();
        let edit = InWord {
            before_utf16: units(&around.before),
            after_utf16: units(&around.after),
            before: around.new[..cut].to_owned(),
            after: around.new[cut..].to_owned(),
        };
        self.tap.down(wingosen_typing::TapKey::Other, 0);
        self.moved();
        let at = caret - edit.before_utf16 as u64 + units(&edit.before) as u64;
        // A tone taken back typed a letter: the next one is typed after it.
        self.placed = around.retoned.is_some();
        self.retoned = around.retoned.map(|word| (word, at));
        Some(edit)
    }

    /// The template a Space writes out now. Asked before [`Field::key`] and only where several
    /// lines may be written: the shell writes them itself, so nothing here waits for the edit.
    /// None leaves the Space to [`Field::key`].
    pub fn template(&mut self, reading: &Reading) -> Option<Template> {
        if reading.terminal || reading.address_bar || reading.keeps_old_answer || reading.shift {
            return None;
        }
        if self.pending.is_some() || self.settings_seen != settings::changes() {
            return None;
        }
        settings::type_unicode(false);
        let (text, caret) = self.may_edit(reading, false).ok()?;
        // Several lines over the wrong text cannot be taken back: only an answer that shows
        // every key typed will do.
        if self.behind.as_ref().is_some_and(|b| b.missed() || b.shows(text, caret) != Some(true)) {
            return None;
        }
        let word = trailing_word(text)?;
        if reading.lagging {
            let known = !self.unknown_word && word == self.typed && self.next_caret.is_none_or(|at| at == caret);
            if !known || reading.idle || self.may_be_old {
                return None;
            }
        }
        let (gone, insert) = self.template_of_word(text, word).or_else(|| self.template_of_run(text))?;
        self.moved();
        if reading.lagging {
            self.typed.clear();
            self.new_keys("");
            self.unknown_word = false;
        }
        Some(Template { delete_utf16: gone, lines: insert })
    }

    /// Whether the keys typed end in the abbreviation of a template, by what is remembered alone:
    /// the shell asks before it reads the text.
    pub fn template_due(&self) -> bool {
        let lines = |key: &str| wingosen_typing::paste_text(key).is_some_and(|t| t.contains('\n'));
        lines(&self.typed)
            || self.symbols.clone().key(RunKey::Space, raw_after_slash_on()).is_some_and(|run| wingosen_typing::symbol_candidates(&run).any(lines))
    }

    fn template_of_word(&mut self, text: &str, word: &str) -> Option<(usize, String)> {
        if word.is_empty() || !wingosen_typing::at_word_start(text, word) || self.after_slash(text, text.encode_utf16().count() as u64) {
            return None;
        }
        abbreviations_for(&mut self.word, Key::Char(' '), false);
        self.word.sync_text(text);
        let lines = self.word.end_pastes().filter(|t| t.contains('\n'))?;
        Some((word.encode_utf16().count(), lines))
    }

    /// One with a digit or a symbol, as [`Field::symbol_edit`] finds it.
    fn template_of_run(&self, text: &str) -> Option<(usize, String)> {
        let run = self.symbols.clone().key(RunKey::Space, raw_after_slash_on())?;
        let (lead, lines) = wingosen_typing::symbol_candidates(&run)
            .find_map(|k| wingosen_typing::paste_text(k).map(|t| (run.len() - k.len(), t)))
            .filter(|(_, t)| t.contains('\n'))?;
        let starts_word = self.symbols.starts_word();
        let shown = wingosen_typing::symbol_run_forms(&run)
            .into_iter()
            .filter(|form| form.starts_with(&run[..lead]) && (starts_word || *form == run))
            .find(|form| wingosen_typing::at_word_start(text, form))?;
        Some((shown[lead..].encode_utf16().count(), lines))
    }

    /// Follows the key for abbreviations with a digit or a symbol: Some with the keys typed since
    /// a word start when Space, Enter or punctuation ends them. Only where the text is read as it is.
    fn symbol_run(&mut self, key: Key, reading: &Reading) -> Option<String> {
        // In a terminal Enter runs the line: it is run as typed.
        if reading.address_bar || (reading.terminal && key == Key::Enter) {
            self.symbols.forget();
            return None;
        }
        let typed = match key {
            Key::Char(' ') => RunKey::Space,
            Key::Char('\t') => RunKey::Break,
            Key::Char(ch) => RunKey::Typed(ch),
            Key::Enter => RunKey::Enter,
        };
        if matches!(typed, RunKey::Typed(_)) && self.symbols.begins_unknown() {
            // The keys do not tell what is before the run: the text does.
            let starts = reading.before.is_some_and(|before| before.chars().next_back().is_none_or(char::is_whitespace));
            self.symbols.set_starts_word(starts);
        }
        let ended = match key {
            // In a terminal punctuation may go on with the word. An editor that closes brackets
            // itself steps over the one typed; VS Code does not tell what is after the caret.
            Key::Char(ch)
                if !reading.terminal
                    && !(wingosen_typing::may_step_over(ch) && (reading.after == Some(Some(ch)) || reading.keeps_old_answer))
                    && !wingosen_typing::composes_inside_words_only(ch)
                    && !self.word.composes_with(ch) =>
            {
                // A longer abbreviation may still be coming (`h2o.vn`).
                self.symbols.ended_by(ch).filter(|run| {
                    !wingosen_typing::symbol_candidates(run).any(|k| wingosen_typing::symbol_key_starts(&format!("{k}{ch}")))
                })
            }
            _ => None,
        };
        ended.or(self.symbols.key(typed, raw_after_slash_on()))
    }

    /// The edit that writes an abbreviation's text over `run`, when the run holds one and is
    /// right before the caret at a word start. The key is written with it; Enter goes through.
    fn symbol_edit(&mut self, run: &str, key: Key, reading: &Reading) -> Option<Outcome> {
        if self.pending.is_some() || self.settings_seen != settings::changes() {
            return None;
        }
        let (lead, written) = wingosen_typing::symbol_candidates(run)
            .find_map(|k| wingosen_typing::symbol_text(k).map(|t| (run.len() - k.len(), t)))?;
        let (text, caret) = self.may_edit(reading, false).ok()?;
        // The letters show as Vietnamese typing made them (`â1` for `aa1`); begun inside a
        // word, only the plain keys tell the run from it.
        let starts_word = self.symbols.starts_word();
        let shown = wingosen_typing::symbol_run_forms(run)
            .into_iter()
            .filter(|form| form.starts_with(&run[..lead]) && (starts_word || form == run))
            .find(|form| wingosen_typing::at_word_start(text, form))?;
        let from = &shown[lead..];
        let mut insert = written;
        if let Key::Char(ch) = key {
            insert.push(ch);
        }
        let delete_utf16 = from.encode_utf16().count();
        let expect = format!("{}{insert}", &text[..text.len() - from.len()]);
        let edit = Edit { delete_utf16, delete_after_utf16: 0, insert: insert.clone(), read_back_utf16: expect.encode_utf16().count(), pass_key: key == Key::Enter };
        self.word.reset();
        self.edits += 1;
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: reading.lagging,
            expect,
            caret: caret - delete_utf16 as u64 + insert.encode_utf16().count() as u64,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end: None,
        });
        if reading.lagging {
            // The abbreviation ends a word: what follows is a word typed here from its start.
            self.typed.clear();
            self.new_keys("");
            self.unknown_word = false;
            self.fresh_start = None;
            self.next_caret = Some(caret - delete_utf16 as u64 + insert.encode_utf16().count() as u64);
        }
        Some(Outcome::Replace(edit))
    }

    /// Follows the key for the capital that starts a sentence or a line: Some with the capital
    /// when this key is a letter to type as one. Only where the text is read as it is.
    fn capital_key(&mut self, key: Key, reading: &Reading) -> Option<char> {
        let options = settings::capitals();
        if !options.any() || reading.terminal || reading.address_bar {
            self.capital.forget();
            return None;
        }
        let (typed, letter) = match key {
            Key::Char(ch) => (CapitalKey::Typed(ch), Some(ch)),
            Key::Enter => (CapitalKey::Enter, None),
        };
        let sure = self.capital.key(typed, options)?;
        if self.slash.raw() {
            return None;
        }
        let starts_line = || {
            // Where answers lag, the text read may be the one before the last key.
            if reading.lagging {
                return None;
            }
            let before = reading.before?;
            // All blank and cut short by the read: the line may start further back.
            let whole = reading.selection.is_some_and(|s| s.0 == before.encode_utf16().count() as u64);
            Some(start_of_line(before) && (whole || !before.trim().is_empty()))
        };
        (sure || starts_line() == Some(true)).then(|| letter.map(|ch| ch.to_ascii_uppercase())).flatten()
    }

    /// A letter or digit of a word composed as marked text, which the shell holds and this
    /// field does not see: followed for the capital that starts a sentence, and Some with the
    /// capital when this key is to be composed as one. Only the keys typed tell where a
    /// sentence starts there, as where answers lag.
    pub fn composed_letter(&mut self, ch: char) -> Option<char> {
        let options = settings::capitals();
        if !options.any() {
            self.capital.forget();
            return None;
        }
        self.capital.key(CapitalKey::Typed(ch), options)?.then(|| ch.to_ascii_uppercase())
    }

    /// Where answers lag: `letter`, a capital, is followed as the key typed, so the word it
    /// starts is the one remembered, and written in place of the key where that key would
    /// have gone through. Nothing is erased, so no answer has to be believed for it.
    fn capital_typed(&mut self, letter: char, key: Key, reading: &Reading) -> Outcome {
        let sure = !self.banned()
            && reading.password == Answer::No
            && reading.secure_input == Answer::No
            && !reading.distrusted
            && reading.selection.is_some_and(|s| s.1 == 0);
        // An edit still unsettled: its answer is the old one, and two edits cannot be awaited.
        let (Some(text), Some((at, _)), true, None) = (reading.before, reading.selection, sure, self.pending.as_ref()) else {
            return self.typed_key(key, reading);
        };
        match self.typed_key(Key::Char(letter), reading) {
            Outcome::Pass if self.pending.is_none() => {
                let expect = format!("{text}{letter}");
                let edit = Edit { delete_utf16: 0, delete_after_utf16: 0, insert: letter.to_string(), read_back_utf16: expect.encode_utf16().count(), pass_key: false };
                self.edits += 1;
                self.pending = Some(Pending {
                    serial: self.edits,
                    lagging: true,
                    expect,
                    caret: at + 1,
                    was: text.to_owned(),
                    was_caret: at,
                    late: false,
                    line_end: None,
                });
                Outcome::Replace(edit)
            }
            other => other,
        }
    }

    /// The edit that types `letter`, a capital, in place of the key.
    fn capital_edit(&mut self, letter: char, reading: &Reading) -> Option<Outcome> {
        if self.pending.is_some() || self.settings_seen != settings::changes() {
            return None;
        }
        let (text, caret) = self.may_edit(reading, false).ok()?;
        let expect = format!("{text}{letter}");
        let edit = Edit { delete_utf16: 0, delete_after_utf16: 0, insert: letter.to_string(), read_back_utf16: expect.encode_utf16().count(), pass_key: false };
        self.word.reset();
        self.edits += 1;
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: false,
            expect,
            caret: caret + 1,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end: None,
        });
        Some(Outcome::Replace(edit))
    }

    /// Follows the key for two spaces and two hyphens: Some when it is the second of a pair that
    /// is switched on. Only where the text is read as it is: not in a terminal, and not where the
    /// answers lag.
    fn quick_pair(&mut self, key: Key, reading: &Reading) -> Option<QuickEdit> {
        let options = settings::quick();
        if !options.any() || reading.terminal || reading.address_bar {
            self.quick.forget();
            return None;
        }
        let typed = if let Key::Char(ch) = key { Some(ch) } else { None };
        // A path keeps its hyphens.
        self.quick.key(typed, options, typed == Some('-') && self.slash.raw())
    }

    /// The edit for the second key of a pair, when the first one is right before the caret.
    fn quick_edit(&mut self, quick: QuickEdit, reading: &Reading) -> Option<Outcome> {
        if self.pending.is_some() || self.settings_seen != settings::changes() {
            return None;
        }
        let (text, caret) = self.may_edit(reading, false).ok()?;
        if Some(caret) != self.quick_caret || !text.ends_with(quick.from) {
            return None;
        }
        let delete_utf16 = quick.from.encode_utf16().count();
        let expect = format!("{}{}", &text[..text.len() - quick.from.len()], quick.to);
        let edit = Edit {
            delete_utf16,
            delete_after_utf16: 0,
            insert: quick.to.to_owned(),
            read_back_utf16: expect.encode_utf16().count(),
            pass_key: false,
        };
        self.word.reset();
        self.edits += 1;
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: reading.lagging,
            expect,
            caret: caret - delete_utf16 as u64 + quick.to.encode_utf16().count() as u64,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end: None,
        });
        self.quick_caret = None;
        if reading.lagging {
            // The pair ends a word: what follows is a word typed here from its start.
            self.typed.clear();
            self.new_keys("");
            self.unknown_word = false;
            self.fresh_start = None;
            self.next_caret = Some(caret - delete_utf16 as u64 + quick.to.encode_utf16().count() as u64);
        }
        Some(Outcome::Replace(edit))
    }

    /// In an address bar the first Backspace took the suggestion, not a letter, when the answer
    /// shows one letter more than was counted, with the caret behind it.
    fn keep_after_suggestion(&mut self, erased: Erased, reading: &Reading) {
        let gone = erased.times - 1;
        let left = erased.typed.chars().count().saturating_sub(gone);
        let typed: String = erased.typed.chars().take(left).collect();
        let caret = erased.typed[typed.len()..].encode_utf16().count() as u64;
        let caret = erased.caret.checked_sub(caret);
        if !reading.address_bar
            || reading.idle
            || typed.is_empty()
            || reading.before.and_then(trailing_word) != Some(typed.as_str())
            || reading.selection.map(|s| s.0) != caret
        {
            return;
        }
        self.typed = typed;
        self.unknown_word = false;
        self.may_be_old = false;
        self.ended = None;
        self.next_caret = caret;
        if gone == 0 {
            self.keys = Some(erased.keys);
            self.owed = erased.owed;
        }
    }

    fn typed_key(&mut self, key: Key, reading: &Reading) -> Outcome {
        if !reading.lagging {
            return self.decide(key, reading);
        }
        if let Some(erased) = self.erased.take() {
            self.keep_after_suggestion(erased, reading);
        }
        let Key::Char(ch) = key else {
            // A word is put back at the end of a line only when the answer
            // is fresh and ends with exactly the word this session typed.
            let shown = reading.before.and_then(trailing_word);
            let known = !self.unknown_word
                && !self.typed.is_empty()
                && shown == Some(self.typed.as_str())
                && !reading.idle
                && !self.may_be_old
                && self.pending.as_ref().is_none_or(|p| !p.late);
            if known {
                if self.next_caret.is_some_and(|at| reading.selection.map(|s| s.0) != Some(at)) {
                    self.drop_keys();
                }
                self.catching = self.catch_up(reading);
            }
            let outcome = if known { self.decide(key, reading) } else { Outcome::Pass };
            self.catching = None;
            self.refusal = None;
            if !matches!(outcome, Outcome::Replace(_)) {
                self.pending = None;
                self.word.reset();
            }
            // A new line starts a new word.
            self.new_keys("");
            self.typed.clear();
            self.unknown_word = false;
            self.may_be_old = true;
            return outcome;
        };
        self.ended = None;
        // The application still describes the text as it was before the
        // last edit: that edit's own result stands in for the answer.
        let stood_in = self.stood_in(reading);
        // What the application goes on answering through a row of edits.
        let old_answer = stood_in.map(|p| (p.was.clone(), p.was_caret));
        let (expect, caret) = stood_in.map_or((None, 0), |p| (Some(p.expect.clone()), p.caret));
        let standing = Reading { before: expect.as_deref(), selection: Some((caret, 0)), ..*reading };
        let reading = if expect.is_some() { &standing } else { reading };
        // Taken after a pause too: this key renews the answer for the next one.
        let may_be_old = std::mem::take(&mut self.may_be_old);
        let idle = reading.idle || may_be_old;
        let ends_word = trailing_word(ch.encode_utf8(&mut [0; 4])).is_none_or(str::is_empty);
        let shown = reading.before.and_then(trailing_word);
        let fresh_start = self.fresh_start.take();
        let kept_start = std::mem::take(&mut self.kept_start);
        let continues = !self.unknown_word && shown == Some(self.typed.as_str());
        // A busy Chrome has the newest key at the caret of an older one, where it looks like the
        // start of a word. It is one when the caret moved and the key before it is there too.
        // After a pause the answer may be old, and its caret says nothing.
        let at = reading.selection.filter(|s| s.1 == 0 && !reading.idle).map(|s| s.0);
        let same_caret = std::mem::replace(&mut self.last_caret, at).is_some_and(|was| Some(was) == at);
        let two = self.recent.char_indices().rev().nth(1).map_or("", |(at, _)| &self.recent[at..]);
        let in_place = !same_caret && (at == Some(1) || reading.before.is_some_and(|b| b.ends_with(two)));
        if !continues && in_place && fresh_start.is_some() && shown == fresh_start.as_deref() {
            // The text did change during the pause: the word starts at the
            // key that followed it.
            self.typed = fresh_start.unwrap_or_default();
            let first = self.typed.clone();
            self.new_keys(&first);
            // That key went through at the caret this answer shows.
            self.next_caret = reading.selection.map(|s| s.0);
            self.unknown_word = false;
            self.pending = None;
            self.word.reset();
            if kept_start && let Some(text) = reading.before {
                self.word.sync_text(text);
                self.word.lock();
            }
            let alone = reading.before == Some(self.typed.as_str()) && reading.selection == Some((1, 0));
            if alone && reading.password == Answer::No && reading.secure_input == Answer::No && reading.after.unwrap_or(None).is_none() {
                // That key was typed into an empty field: the same end to a
                // password ban as an empty field read before a key.
                self.password_ban = false;
            }
        }
        if idle && !ends_word {
            // This answer may be old. Unless the key edits, it goes
            // through and renews it, and the next answer tells whether the
            // word starts here.
            self.fresh_start = Some(ch.to_string());
        }
        if self.unknown_word {
            self.drop_keys();
            if ends_word {
                self.unknown_word = false;
                self.typed.clear();
                self.new_keys("");
            }
            self.pending = None;
            return self.refuse(Refusal::Mismatch);
        }
        // The answer is believed only when it ends with exactly the word
        // this session typed.
        if shown != Some(self.typed.as_str()) {
            self.drop_keys();
            if ends_word {
                self.new_keys("");
            }
            self.unknown_word = !ends_word;
            self.typed.clear();
            self.pending = None;
            if !ends_word {
                // The text is not what was remembered: this key may start
                // a word in it. It goes through, and the next answer tells.
                self.fresh_start = Some(ch.to_string());
            }
            if std::mem::take(&mut self.unverified) && !idle {
                // A renewed answer without the edits this session built on:
                // the application dropped them.
                self.ban();
            }
            return self.refuse(Refusal::Mismatch);
        }
        self.unverified = expect.is_some();
        if self.next_caret.is_some_and(|at| reading.selection.map(|s| s.0) != Some(at)) {
            // The caret is not where the keys left it.
            self.drop_keys();
        }
        if idle {
            // This answer may be old: a word begun before it is not worked
            // out again. One that starts at this key is followed, and the
            // next answer must show the caret where this key left it.
            if self.typed.is_empty() {
                self.new_keys("");
            } else {
                self.drop_keys();
            }
        }
        self.catching = self.catch_up(reading);
        self.in_bar |= self.catching.is_some();
        let outcome = self.decide(key, reading);
        self.catching = None;
        let at = reading.selection.map_or(0, |s| s.0);
        match &outcome {
            Outcome::Replace(_) if idle => {
                // Not on an answer that may be old: the key goes through
                // as typed and renews it.
                self.drop_keys();
                self.pending = None;
                self.typed.push(ch);
                self.typed = trailing_word(&self.typed).unwrap_or("").to_owned();
                return self.refuse(Refusal::Mismatch);
            }
            Outcome::Replace(edit) => {
                if let (Some(pending), Some((was, was_caret))) = (self.pending.as_mut(), old_answer) {
                    pending.was = was;
                    pending.was_caret = was_caret;
                }
                self.fresh_start = None;
                let keep = self.typed.encode_utf16().count().saturating_sub(edit.delete_utf16);
                let mut word: String = String::from_utf16_lossy(&self.typed.encode_utf16().take(keep).collect::<Vec<_>>());
                word.push_str(&edit.insert);
                self.typed = trailing_word(&word).unwrap_or("").to_owned();
                if let Some(keys) = self.keys.as_mut() {
                    keys.push(ch);
                }
                self.next_caret = Some(at - edit.delete_utf16 as u64 + edit.insert.encode_utf16().count() as u64);
                if self.typed.is_empty() {
                    self.new_keys("");
                    self.ended = self.reopen.given_back().map(str::to_owned);
                }
            }
            // The key is typed as it is: an earlier edit has yet to show, or
            // the page offers a completion, which the next letters may end.
            Outcome::Pass
                if matches!(self.refusal, None | Some(Refusal::EditPending | Refusal::Selection | Refusal::InsideWord)) =>
            {
                if ends_word && self.refusal.is_none() && !self.typed.is_empty() {
                    self.ended = Some(self.typed.clone());
                }
                self.typed.push(ch);
                self.typed = trailing_word(&self.typed).unwrap_or("").to_owned();
                match self.refusal {
                    None => {}
                    Some(Refusal::Selection) => self.owed = true,
                    _ => self.drop_keys(),
                }
                if let Some(keys) = self.keys.as_mut() {
                    keys.push(ch);
                }
                self.next_caret = self.keys.is_some().then_some(at + ch.len_utf16() as u64);
                if self.typed.is_empty() {
                    self.new_keys("");
                }
            }
            Outcome::Pass => {
                self.drop_keys();
                self.typed.clear();
                self.unknown_word = !ends_word;
            }
        }
        outcome
    }

    /// For an address bar: a key of the word met a suggestion and was typed
    /// as it is. With the suggestion gone, the word is what its keys make,
    /// worked out again from the first one.
    fn catch_up(&self, reading: &Reading) -> Option<(Word, String)> {
        if self.slash.raw() || !self.owed || !(reading.address_bar || self.in_bar) || reading.keeps_old_answer {
            return None;
        }
        Self::replay(self.keys.as_deref()?)
    }

    fn decide(&mut self, key: Key, reading: &Reading) -> Outcome {
        self.offer_guesses(reading);
        let mut caught = self.catching.take();
        self.refusal = None;
        for word in std::iter::once(&mut self.word).chain(caught.as_mut().map(|(word, _)| word)) {
            abbreviations_for(word, key, reading.terminal);
        }
        if let Some(pending) = self.pending.take() {
            let shown = reading.selection.map(|s| s.0) == Some(pending.caret)
                && reading.before.is_some_and(|b| b.ends_with(&pending.expect) || pending.expect.ends_with(b));
            if pending.late && !shown {
                // Not shown yet: nothing more is edited until the shell's
                // second read settles it.
                self.pending = Some(pending);
                return self.refuse(Refusal::EditPending);
            }
            if pending.late {
                self.confirm(pending);
            }
        }
        // Until the space the suggestion may still be wanted: Enter opens what it offers. A space
        // gives it up, and the word gets the marks its keys were owed.
        let over = match reading.selection {
            Some((_, selected)) if key == Key::Char(' ') && reading.address_bar && caught.is_some() => selected,
            _ => 0,
        };
        let (text, caret) = match self.may_edit(reading, over > 0) {
            Ok(read) => read,
            Err(refusal) => return self.refuse(refusal),
        };
        let Some(before) = trailing_word(text) else {
            // Longer than the engine holds.
            return self.refuse(Refusal::WordTooLong);
        };
        let raw = self.after_slash(text, caret);
        self.word.set_raw(raw);
        let lead = &text[..text.len() - before.len()];
        if lead.chars().next_back().is_some_and(is_combining) && !before.is_empty() {
            // A mark with no letter of the word under it.
            return self.refuse(Refusal::DetachedMark);
        }
        let (new, line_end) = match key {
            Key::Char(ch) if caught.is_some() && (is_word_char(ch) || self.word.composes_with(ch) || self.word.is_word_end(ch)) => {
                let (mut word, was) = caught.unwrap_or_default();
                let new = word.type_key(ch, &was).to_owned();
                // The keys go on deciding this word: the engine that reads
                // the text starts afresh after it.
                self.word.reset();
                if new == format!("{before}{ch}") {
                    // The key, typed as it is, leaves what the keys make.
                    return Outcome::Pass;
                }
                (new, None)
            }
            Key::Enter if caught.is_some() => {
                let (mut word, was) = caught.unwrap_or_default();
                let new = if ends_line(&mut word, reading.terminal) { word.end_line() } else { was };
                self.word.reset();
                if new == before {
                    return Outcome::Pass;
                }
                (new, Some(before.to_owned()))
            }
            Key::Char(ch) if is_word_char(ch) || self.word.composes_with(ch) => {
                if let Some(keys) = self.reopen.key(ch, before) {
                    // The text before the word is taken in first, as for a word begun here.
                    self.word.reset();
                    self.word.sync_text(lead);
                    let Some(new) = reopen::retype(&mut self.word, &keys) else {
                        self.word.reset();
                        return Outcome::Pass;
                    };
                    (new, None)
                } else {
                    self.word.sync_text(text);
                    if !self.word.would_change(ch) {
                        return Outcome::Pass;
                    }
                    self.reopen.forget();
                    (self.word.type_key(ch, before).to_owned(), None)
                }
            }
            Key::Char(ch) if self.word.is_word_end(ch) => {
                if before.is_empty() {
                    self.reopen.forget();
                    return Outcome::Pass;
                }
                // A chat abbreviation is written out only where Backspace can bring it back
                // (`take_back`): the text must be read as it is.
                let here = !reading.terminal && !reading.address_bar && !(reading.shift && ch == ' ');
                self.word.set_gives_back(here);
                self.word.set_guess_writes(here);
                self.word.set_drop_tail(here);
                self.word.set_fix_misspellings(settings::fixes_misspellings());
                self.word.sync_text(text);
                if !self.word.end_changes(ch) {
                    self.reopen.ended_as_typed(before);
                    return Outcome::Pass;
                }
                let new = self.word.type_key(ch, before).to_owned();
                self.reopen.ended(before, &new);
                (new, None)
            }
            Key::Char(_) => {
                self.word.reset();
                return Outcome::Pass;
            }
            Key::Enter => {
                if before.is_empty() {
                    return Outcome::Pass;
                }
                self.word.sync_text(text);
                if !ends_line(&mut self.word, reading.terminal) {
                    return Outcome::Pass;
                }
                (self.word.end_line(), Some(before.to_owned()))
            }
        };
        let before = match self.word.take_reach() {
            0 => before,
            reach => {
                // A key moved back across a space: the word before is written with it.
                self.reopen.forget();
                match lead.char_indices().rev().nth(reach - 1) {
                    Some((at, _)) => &text[at..],
                    None => {
                        self.word.field_edit_failed();
                        return Outcome::Pass;
                    }
                }
            }
        };
        let (mut del_chars, mut insert) = suffix_edit(before, &new);
        if del_chars == 0 && insert.is_empty() {
            // The key is taken and the word stays as it is (a mark taken
            // back that was never shown): its last letter is written again,
            // an edit that can be read back.
            let Some(last) = before.chars().next_back() else { return Outcome::Pass };
            del_chars = 1;
            insert = &before[before.len() - last.len_utf8()..];
        }
        let delete_utf16: usize = before.chars().rev().take(del_chars).map(char::len_utf16).sum();
        let kept = &text[..text.len() - before.chars().rev().take(del_chars).map(char::len_utf8).sum::<usize>()];
        let expect = format!("{kept}{insert}");
        let grown = insert.encode_utf16().count() as u64;
        let edit = Edit {
            delete_utf16,
            delete_after_utf16: over as usize,
            insert: insert.to_owned(),
            read_back_utf16: expect.encode_utf16().count(),
            pass_key: line_end.is_some(),
        };
        self.edits += 1;
        self.pending = Some(Pending {
            serial: self.edits,
            lagging: reading.lagging,
            expect,
            caret: caret - delete_utf16 as u64 + grown,
            was: text.to_owned(),
            was_caret: caret,
            late: false,
            line_end,
        });
        Outcome::Replace(edit)
    }

    /// Checks an edit against what the shell read back right after making
    /// it. Confirmed only when the field shows exactly the text the edit
    /// should leave, with the caret after it. Whatever this returns, the key
    /// must not be typed again by anyone: an edit can still land.
    pub fn written(&mut self, read_back: Option<&str>, caret: Option<u64>) -> Written {
        let Some(mut pending) = self.pending.take() else {
            self.ban();
            return Written::Unconfirmed;
        };
        if read_back == Some(pending.expect.as_str()) && caret == Some(pending.caret) {
            self.confirm(pending);
            return Written::Confirmed;
        }
        let as_it_was = caret == Some(pending.was_caret)
            && read_back.is_some_and(|b| pending.was.ends_with(b) || b.ends_with(&pending.was));
        if !as_it_was {
            self.ban();
            return Written::Unconfirmed;
        }
        pending.late = true;
        self.pending = Some(pending);
        Written::Late
    }

    /// Names the edit just made, for [`Field::settle`].
    pub fn edit_serial(&self) -> u64 {
        self.edits
    }

    /// A look at a late edit before [`Field::settle`]: true when it shows, or was settled
    /// already. An application may empty the field soon after, which must not look like an edit
    /// it dropped. False changes nothing.
    pub fn peek(&mut self, serial: u64, read_back: Option<&str>, caret: Option<u64>) -> bool {
        let kept_on = self.typed_on(read_back, caret);
        match self.pending.take_if(|p| p.late && p.serial == serial) {
            None => true,
            Some(pending) if !pending.lagging && (kept_on || pending.shown(read_back, caret)) => {
                self.confirm(pending);
                true
            }
            pending => {
                self.pending = pending;
                false
            }
        }
    }

    /// The shell's second read of a late edit, the last word on it: true
    /// when it shows, banned when it does not. Does nothing when a key
    /// settled the edit meanwhile.
    pub fn settle(&mut self, serial: u64, read_back: Option<&str>, caret: Option<u64>) -> bool {
        let kept_on = self.typed_on(read_back, caret);
        let Some(pending) = self.pending.take_if(|p| p.late && p.serial == serial) else { return true };
        if kept_on || pending.shown(read_back, caret) {
            self.confirm(pending);
            true
        } else if pending.line_end.is_some() && read_back == Some("") && caret == Some(0) {
            // The Enter that made the edit sent the text off, as in a chat box.
            self.word.reset();
            true
        } else if pending.lagging {
            // Left for the next key, whose answer is renewed; an edit that
            // was dropped then disagrees with the word typed.
            self.pending = Some(pending);
            true
        } else {
            self.ban();
            false
        }
    }

    /// A read shows the edit with keys typed since behind it.
    fn typed_on(&self, read_back: Option<&str>, caret: Option<u64>) -> bool {
        let (Some(behind), Some(back), Some(caret)) = (&self.behind, read_back, caret) else { return false };
        behind.shows(back, caret).is_some()
    }

    fn confirm(&mut self, pending: Pending) {
        if let Some(before) = pending.line_end {
            self.word.type_line_end(&before);
        }
    }

    /// Why the last key was not considered for an edit, `None` when the
    /// field allowed one.
    pub fn refusal(&self) -> Option<Refusal> {
        self.refusal
    }

    fn refuse(&mut self, refusal: Refusal) -> Outcome {
        self.refusal = Some(refusal);
        self.reopen.forget();
        self.word.reset();
        Outcome::Pass
    }

    fn ban(&mut self) {
        self.drop_keys();
        self.stop_following();
        self.edit_ban = true;
        self.reopen.forget();
        self.erased = None;
        // A key moved back that the field did not show moved nothing, and is not learned.
        self.word.field_edit_failed();
        self.word.reset();
    }

    /// The decision table: the text before the caret and the caret position
    /// when every question has a clear answer that allows an edit. `over`:
    /// the edit replaces the selected text as well.
    fn may_edit<'a>(&mut self, r: &Reading<'a>, over: bool) -> Result<(&'a str, u64), Refusal> {
        // Asked first: a password field usually holds Secure Input itself,
        // and must stay banned after "show password" lets go of it.
        if r.password == Answer::Yes {
            self.password_ban = true;
        } else if r.terminal && r.password == Answer::No && r.secure_input == Answer::No {
            // A prompt in a terminal is over once nothing signals it: the
            // line after it is not a password. An ordinary field stays
            // banned, because "show password" looks the same from here.
            self.password_ban = false;
        } else if r.browser
            && r.password == Answer::No
            && r.secure_input == Answer::No
            && r.selection == Some((0, 0))
            && r.before == Some("")
            && r.after.unwrap_or(None).is_none()
        {
            // A browser is not left between a login and the next thing
            // typed. An empty field is not the one whose password was just
            // shown: that one still holds what was typed.
            self.password_ban = false;
        }
        if self.banned() {
            return Err(Refusal::Banned);
        }
        if r.distrusted {
            return Err(Refusal::Distrusted);
        }
        if r.secure_input != Answer::No {
            return Err(Refusal::SecureInput);
        }
        if r.password != Answer::No {
            return Err(Refusal::Password);
        }
        if r.hidden_input != Answer::No {
            return Err(Refusal::HiddenInput);
        }
        if r.document_access != Answer::Yes {
            return Err(Refusal::NoDocumentAccess);
        }
        let (caret, selected) = r.selection.ok_or(Refusal::NoCaret)?;
        let text = r.before.ok_or(Refusal::TextBeforeUnreadable)?;
        let after = match r.after {
            Some(after) => after,
            // Measured in these browsers: asked for one character, they
            // answer whenever there is one.
            None if r.browser => None,
            None => return Err(Refusal::TextAfterUnreadable),
        };
        if selected > 0 && !over {
            return Err(Refusal::Selection);
        }
        if !over && after.is_some_and(joins_word) {
            return Err(Refusal::InsideWord);
        }
        if (text.encode_utf16().count() as u64) > caret {
            return Err(Refusal::TextBeforeUnreadable);
        }
        Ok((text, caret))
    }
}

/// The row of the decision table that kept the last key from being
/// considered for an edit. Says nothing about the key or the text.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    Banned = 1,
    SecureInput = 2,
    Password = 3,
    NoDocumentAccess = 4,
    NoCaret = 5,
    TextBeforeUnreadable = 6,
    TextAfterUnreadable = 7,
    Selection = 8,
    InsideWord = 9,
    WordTooLong = 10,
    DetachedMark = 11,
    EditPending = 12,
    Distrusted = 13,
    HiddenInput = 14,
    Mismatch = 15,
}

/// In a terminal only Space writes an abbreviation out: anywhere else on the line it may be part of
/// a command, and Enter runs the line as shown.
pub(crate) fn abbreviations_for(word: &mut Word, key: Key, terminal: bool) {
    word.set_line_macros(!terminal);
    word.set_macros_here(!terminal || matches!(key, Key::Char(ch) if ch == ' ' || is_word_char(ch)));
}

/// Whether Enter changes the word. In a terminal it only brings an English word back.
fn ends_line(word: &mut Word, terminal: bool) -> bool {
    if terminal { word.line_end_restores() } else { word.line_end_changes() }
}

fn is_combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// Characters of text the shell should read before the caret: the longest
/// word and the lead that tells it from another, in UTF-16 units. Chromium
/// hands out 100 before the caret and gives no answer at all to a longer
/// question (measured in Chrome 159).
pub const READ_UTF16: usize = 96;
const _: () = assert!(READ_UTF16 >= wingosen_typing::MAX_WORD_CHARS + LEAD_CHARS && READ_UTF16 <= 100);

#[cfg(test)]
mod slow_tests;
#[cfg(test)]
mod tests;

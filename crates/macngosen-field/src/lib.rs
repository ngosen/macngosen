//! Decides, key by key, whether the word before the caret may be rewritten
//! in place, and checks afterwards that the field took the rewrite.
//!
//! Nothing here touches macOS: the shell reads the field and passes what it
//! read as a [`Reading`].

pub mod console;
pub mod ffi;
pub mod memory;
pub mod tty;

use wingosen_typing::{LEAD_CHARS, Word, is_word_char, joins_word, suffix_edit, trailing_word};

/// An answer the shell got from the system. `Unknown` covers a failed call,
/// a missing permission and a value it does not understand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Yes,
    No,
    Unknown,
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
    pub insert: String,
    /// UTF-16 units to read back before the new caret for [`Field::written`].
    pub read_back_utf16: usize,
    /// The key still goes to the application after the edit (Enter).
    pub pass_key: bool,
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
    /// The word a line end replaces: typed into the engine once written.
    line_end: Option<String>,
}

/// One input session: the word being typed and whether rewriting is banned.
pub struct Field {
    word: Word,
    /// A password field was seen. Lifts in a terminal when the prompt ends.
    password_ban: bool,
    /// An edit could not be confirmed. Lifts only with a new session.
    edit_ban: bool,
    pending: Option<Pending>,
    refusal: Option<Refusal>,
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

impl Field {
    pub fn new() -> Self {
        Self { word: Word::new(), password_ban: false, edit_ban: false, pending: None, refusal: None }
    }

    /// The session was activated: the only thing that lifts a ban.
    pub fn activated(&mut self) {
        self.password_ban = false;
        self.edit_ban = false;
        self.pending = None;
        self.word.reset();
    }

    /// The caret may have moved without a key this crate saw.
    pub fn moved(&mut self) {
        self.pending = None;
        self.word.moved();
    }

    /// The shell saw a password signal between keys: a field can be a
    /// password field while keys do not reach the input method at all.
    pub fn password_seen(&mut self) {
        self.pending = None;
        self.password_ban = true;
        self.word.reset();
    }

    /// The application erased a character (Backspace). The next read shows
    /// the shorter word; an edit still pending can no longer be checked
    /// against the text it should have left.
    pub fn erased(&mut self) {
        self.pending = None;
    }

    pub fn banned(&self) -> bool {
        self.password_ban || self.edit_ban
    }

    /// Decides what one key does. Asked afresh for every key: only a ban is
    /// remembered.
    pub fn key(&mut self, key: Key, reading: &Reading) -> Outcome {
        self.refusal = None;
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
        let (text, caret) = match self.may_edit(reading) {
            Ok(read) => read,
            Err(refusal) => return self.refuse(refusal),
        };
        let Some(before) = trailing_word(text) else {
            // Longer than the engine holds.
            return self.refuse(Refusal::WordTooLong);
        };
        let lead = &text[..text.len() - before.len()];
        if lead.chars().next_back().is_some_and(is_combining) && !before.is_empty() {
            // A mark with no letter of the word under it.
            return self.refuse(Refusal::DetachedMark);
        }
        let (new, line_end) = match key {
            Key::Char(ch) if is_word_char(ch) || self.word.composes_with(ch) => {
                self.word.sync_text(text);
                if !self.word.would_change(ch) {
                    return Outcome::Pass;
                }
                (self.word.type_key(ch, before).to_owned(), None)
            }
            Key::Char(ch) if self.word.is_word_end(ch) => {
                if before.is_empty() {
                    return Outcome::Pass;
                }
                self.word.sync_text(text);
                if !self.word.end_changes(ch) {
                    return Outcome::Pass;
                }
                (self.word.type_key(ch, before).to_owned(), None)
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
                if !self.word.line_end_changes() {
                    return Outcome::Pass;
                }
                (self.word.end_line(), Some(before.to_owned()))
            }
        };
        if self.word.take_reach() > 0 {
            // A key moved back across a space: not offered on macOS yet.
            self.word.reset();
            return Outcome::Pass;
        }
        let (del_chars, insert) = suffix_edit(before, &new);
        let delete_utf16: usize = before.chars().rev().take(del_chars).map(char::len_utf16).sum();
        let kept = &text[..text.len() - before.chars().rev().take(del_chars).map(char::len_utf8).sum::<usize>()];
        let expect = format!("{kept}{insert}");
        let grown = insert.encode_utf16().count() as u64;
        let edit = Edit {
            delete_utf16,
            insert: insert.to_owned(),
            read_back_utf16: expect.encode_utf16().count(),
            pass_key: line_end.is_some(),
        };
        self.pending = Some(Pending {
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

    /// The shell's second read of a late edit, the last word on it: true
    /// when it shows, banned when it does not. Does nothing when a key
    /// settled the edit meanwhile.
    pub fn settle(&mut self, read_back: Option<&str>, caret: Option<u64>) -> bool {
        let Some(pending) = self.pending.take_if(|p| p.late) else { return true };
        if read_back == Some(pending.expect.as_str()) && caret == Some(pending.caret) {
            self.confirm(pending);
            true
        } else {
            self.ban();
            false
        }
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
        self.word.reset();
        Outcome::Pass
    }

    fn ban(&mut self) {
        self.edit_ban = true;
        self.word.reset();
    }

    /// The decision table: the text before the caret and the caret position
    /// when every question has a clear answer that allows an edit.
    fn may_edit<'a>(&mut self, r: &Reading<'a>) -> Result<(&'a str, u64), Refusal> {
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
        if selected > 0 {
            return Err(Refusal::Selection);
        }
        if after.is_some_and(joins_word) {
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
}

fn is_combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// Characters of text the shell should read before the caret: the longest
/// word and the lead that tells it from another, in UTF-16 units.
pub const READ_UTF16: usize = 2 * (wingosen_typing::MAX_WORD_CHARS + LEAD_CHARS);

#[cfg(test)]
mod tests;

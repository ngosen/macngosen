//! The keys an application has yet to show.
//!
//! A slow application answers with its text as it was one or more keys ago. A key decided on
//! that text would be edited into the wrong place, or its mark lost, so it goes through as
//! typed. Once the text shows every key, the word they belong to is written once as they make
//! it.

use wingosen_typing::{Word, is_word_char, raw_after_slash_on, run_in, starts_with_slash, trailing_word};

/// More than this is not written over any more: the user has long read on.
const MOST_CHARS: usize = 40;
/// An application this many keys behind is not followed any further.
const MOST_BEHIND: usize = 12;
/// So many of the keys must be seen in the text before the rest counts as still to come.
const SEEN: usize = 3;

/// The text as the last decision left it, and the keys that went through since.
#[derive(Debug)]
pub struct Behind {
    base: String,
    caret: u64,
    keys: String,
    /// Where in `keys` the first one starts that went through undecided.
    missed: Option<usize>,
}

/// What the keys that went through undecided make.
#[derive(Debug, PartialEq, Eq)]
pub struct Caught {
    /// The end of the text as it is.
    pub have: String,
    /// What it should be, with the key typed now.
    pub want: String,
    /// The word at the caret after that.
    pub word: String,
}

impl Behind {
    pub fn new(base: &str, caret: u64, key: Option<char>) -> Self {
        Self { base: base.to_owned(), caret, keys: key.into_iter().collect(), missed: None }
    }

    /// Finds the place again in a text that is not what was remembered: `recent`, the keys that
    /// went through before `key`, tell how far behind it is. Only from the start of a word on,
    /// so that the word is made of its keys alone.
    pub fn find(text: &str, caret: u64, recent: &str, key: char) -> Option<Self> {
        let ends = [recent.len()].into_iter().chain(recent.char_indices().rev().map(|(at, _)| at)).filter(|&at| at > 0);
        for end in ends.take(MOST_BEHIND) {
            let shown = &recent[..end];
            let (gap, ch) = shown.char_indices().rev().find(|(_, c)| !is_word_char(*c))?;
            let start = gap + ch.len_utf8();
            let seen = shown.char_indices().rev().nth(SEEN - 1).map_or(0, |(at, _)| at).min(gap);
            if text.ends_with(&shown[seen..]) {
                let word = &shown[start..];
                return Some(Self {
                    base: text[..text.len() - word.len()].to_owned(),
                    caret: caret.checked_sub(word.encode_utf16().count() as u64)?,
                    keys: format!("{}{key}", &recent[start..]),
                    missed: Some(0),
                });
            }
        }
        None
    }

    /// The word stays as it is shown: the text with every key in it, none of them left to decide.
    pub fn keep(&mut self) -> String {
        self.missed = None;
        format!("{}{}", self.base, self.keys)
    }

    /// `key` starts a word behind `text`, which nothing is on its way to change.
    pub fn starting(text: &str, caret: u64, key: char) -> Option<Self> {
        let fresh = trailing_word(text).is_some_and(str::is_empty);
        fresh.then(|| Self { base: text.to_owned(), caret, keys: key.to_string(), missed: Some(0) })
    }

    /// Whether the text shows a state since the last decision: Some(true) with every key in it,
    /// Some(false) with keys still to come, None when it is something else.
    pub fn shows(&self, text: &str, caret: u64) -> Option<bool> {
        self.shows_after(&self.base, self.caret, text, caret)
    }

    /// Whether the text shows the keys typed since an edit, but not the edit: measured in Chrome,
    /// which for a moment has the later keys and not the earlier edit. Only so many keys are
    /// waited for, as a page may have dropped the edit.
    pub fn without_edit(&self, was: &str, was_caret: u64, text: &str, caret: u64) -> bool {
        self.keys.chars().count() <= MOST_BEHIND && self.shows_after(was, was_caret, text, caret).is_some()
    }

    fn shows_after(&self, base: &str, mut at: u64, text: &str, caret: u64) -> Option<bool> {
        let same = |full: &str| if text.is_empty() { full.is_empty() } else { full.ends_with(text) || text.ends_with(full) };
        let mut full = base.to_owned();
        let mut keys = self.keys.chars();
        loop {
            let next = keys.clone().next();
            if at == caret {
                if same(&full) {
                    return Some(next.is_none());
                }
                // Measured in Chrome while it is busy: the caret is where it was and the newest
                // key stands before the last letter.
                let mut early = full.clone();
                early.pop();
                if !full.is_empty() && keys.clone().any(|key| same(&format!("{early}{key}"))) {
                    return Some(false);
                }
            }
            let key = keys.next()?;
            full.push(key);
            at += key.len_utf16() as u64;
        }
    }

    /// A key goes through undecided.
    pub fn miss(&mut self, key: char) {
        self.missed.get_or_insert(self.keys.len());
        self.keys.push(key);
    }

    pub fn missed(&self) -> bool {
        self.missed.is_some()
    }

    /// Types the undecided keys and `key` into `word`. None when they cannot be followed.
    /// `raw`: whether the word starts with `/`, for a text that does not reach back to its start.
    pub fn catch_up(&self, word: &mut Word, key: Option<char>, raw: bool) -> Option<Caught> {
        let (decided, undecided) = self.keys.split_at(self.missed?);
        let start = format!("{}{decided}", self.base);
        let first = trailing_word(&start)?;
        let lead = &start[..start.len() - first.len()];
        let have = format!("{first}{undecided}");
        if have.chars().count() > MOST_CHARS || (!first.is_empty() && lead.chars().next_back().is_some_and(crate::is_combining)) {
            return None;
        }
        // Nothing written here is brought back by a Backspace.
        word.set_gives_back(false);
        word.set_drop_tail(false);
        word.set_moves(false, false);
        let whole = self.caret == self.base.encode_utf16().count() as u64;
        let (mut done, mut cur) = (String::new(), first.to_owned());
        for ch in undecided.chars().chain(key) {
            let text = format!("{lead}{done}{cur}");
            word.set_raw(raw_after_slash_on() && run_in(&text, whole).map_or(raw, starts_with_slash));
            word.sync_text(&text);
            if is_word_char(ch) || word.composes_with(ch) {
                if word.would_change(ch) {
                    cur = word.type_key(ch, &cur).to_owned();
                } else {
                    cur.push(ch);
                }
            } else {
                if !cur.is_empty() && word.is_word_end(ch) && word.end_changes(ch) {
                    cur = word.type_key(ch, &cur).to_owned();
                } else {
                    cur.push(ch);
                }
                done.push_str(&std::mem::take(&mut cur));
            }
            if word.take_reach() > 0 {
                return None;
            }
        }
        Some(Caught { have, want: format!("{done}{cur}"), word: cur })
    }
}

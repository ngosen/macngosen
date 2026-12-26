//! A word that is not Vietnamese yet is given back as its keys at the word
//! end ("vieet "). Backspace over that end and the missing mark must still
//! make the word, though the engine cannot read the keys back as one.

use wingosen_typing::{Word, trailing_word};

#[derive(Default)]
pub struct Reopen {
    /// The keys the last key's word end gave back.
    ended: Option<String>,
    /// The keys before the caret, that word end erased.
    open: Option<String>,
}

impl Reopen {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// A word end replaced `before` with `new`, the end included: remembered when that gave
    /// the keys of the word back.
    pub fn ended(&mut self, before: &str, new: &str) {
        self.forget();
        let mut keys = new.chars();
        keys.next_back();
        let keys = keys.as_str();
        let gave_back = !keys.is_empty() && keys != before && made_by(keys).is_some_and(|(_, shown)| shown == before);
        self.ended = gave_back.then(|| keys.to_owned());
    }

    /// The keys the last key's word end gave back.
    pub fn given_back(&self) -> Option<&str> {
        self.ended.as_deref()
    }

    /// Backspace.
    pub fn erased(&mut self) {
        self.open = match self.ended.take() {
            Some(keys) => Some(keys),
            None => self.open.take().and_then(|mut keys| {
                keys.pop();
                (!keys.is_empty()).then_some(keys)
            }),
        };
    }

    /// The letter after `before`, the word at the caret: the keys to type afresh when they make a
    /// Vietnamese word with it. An English word goes on as it is.
    pub fn key(&mut self, ch: char, before: &str) -> Option<String> {
        self.ended = None;
        let mut keys = self.open.take().filter(|keys| keys == before)?;
        keys.push(ch);
        let (mut word, shown) = made_by(&keys)?;
        if shown != keys && !word.end_changes(' ') {
            return Some(keys);
        }
        self.open = Some(keys);
        None
    }

    /// A key that is no letter left `before` as it is.
    pub fn ended_as_typed(&mut self, before: &str) {
        self.ended = self.open.take().filter(|keys| keys == before);
    }
}

/// The engine after `keys`, and the word they make. None when a key does more than that.
fn made_by(keys: &str) -> Option<(Word, String)> {
    let mut word = Word::new();
    let shown = retype(&mut word, keys)?;
    Some((word, shown))
}

/// Types `keys` into `word`, which holds no word.
pub fn retype(word: &mut Word, keys: &str) -> Option<String> {
    let mut shown = String::new();
    for key in keys.chars() {
        shown = word.type_key(key, &shown).to_owned();
        if word.take_reach() > 0 || trailing_word(&shown) != Some(shown.as_str()) {
            return None;
        }
    }
    Some(shown)
}

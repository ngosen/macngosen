//! Recognises a field that shows the input method a stand-in for its text.
//!
//! Google Docs draws its own text and answers every question with a
//! window around the caret: the caret is always at 1, with one character
//! before it, whatever is typed. Nothing typed there can be checked, so
//! the word is composed as marked text, which the document owns.

/// What to do with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Look {
    /// The answers follow the text: edit in place as usual.
    Field = 0,
    /// A stand-in: compose the word as marked text.
    Compose = 1,
    /// A stand-in, found one letter into a word: compose, taking over the
    /// one character before the caret.
    ComposeOver = 2,
}

#[derive(Default)]
pub struct StandIn {
    confirmed: bool,
    /// The last key was the first letter of a word, typed as it is, on an
    /// answer with the caret at 1.
    candidate: bool,
    at_one: bool,
}

impl StandIn {
    pub fn new() -> Self {
        Self::default()
    }

    /// Before a key: the caret, the length of the selection and how many
    /// characters the field returned before the caret.
    pub fn look(&mut self, caret: Option<u64>, selected: u64, before_chars: usize) -> Look {
        if caret.is_some_and(|c| c >= 2) {
            // A caret that moves on with the text: a field after all.
            *self = Self::default();
            return Look::Field;
        }
        if self.confirmed {
            return Look::Compose;
        }
        self.at_one = caret == Some(1) && selected == 0 && before_chars == 1;
        if self.at_one && std::mem::take(&mut self.candidate) {
            // One letter was typed and the caret is where it was.
            self.confirmed = true;
            return Look::ComposeOver;
        }
        self.candidate = false;
        Look::Field
    }

    /// After a key that was typed as it is. `starts_word`: it is a letter
    /// and the key before it was not.
    pub fn typed(&mut self, starts_word: bool) {
        self.candidate = starts_word && self.at_one;
    }

    /// A key went by that is not part of a word.
    pub fn broke(&mut self) {
        self.candidate = false;
    }
}

/// Whether every word in this application is composed as marked text.
///
/// A Chromium browser puts its suggestion after the caret of the address bar
/// as selected text, and nothing is edited next to a selection. Which box
/// has the caret is known only through Accessibility; without that
/// permission the whole browser is composed, which stops the suggestion.
pub fn composes_everywhere(chromium: bool, accessibility: bool) -> bool {
    chromium && !accessibility
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_composed_only_without_the_permission() {
        assert!(composes_everywhere(true, false));
        assert!(!composes_everywhere(true, true));
        assert!(!composes_everywhere(false, false));
    }

    const DOCS: (Option<u64>, u64, usize) = (Some(1), 0, 1);

    fn look(s: &mut StandIn, at: (Option<u64>, u64, usize)) -> Look {
        s.look(at.0, at.1, at.2)
    }

    fn confirmed() -> StandIn {
        let mut s = StandIn::new();
        assert_eq!(look(&mut s, DOCS), Look::Field);
        s.typed(true);
        assert_eq!(look(&mut s, DOCS), Look::ComposeOver);
        s
    }

    #[test]
    fn a_field_whose_caret_follows_the_text_is_never_composed() {
        let mut s = StandIn::new();
        for caret in 0..6 {
            assert_eq!(look(&mut s, (Some(caret), 0, caret as usize)), Look::Field);
            s.typed(caret == 0);
        }
    }

    #[test]
    fn a_caret_that_stays_at_one_after_a_first_letter_is_a_stand_in() {
        let mut s = confirmed();
        assert_eq!(look(&mut s, DOCS), Look::Compose);
    }

    #[test]
    fn a_caret_at_one_twice_in_mid_word_proves_nothing() {
        let mut s = StandIn::new();
        assert_eq!(look(&mut s, DOCS), Look::Field);
        s.typed(false);
        assert_eq!(look(&mut s, DOCS), Look::Field);
    }

    #[test]
    fn a_key_between_the_two_answers_that_is_not_a_letter_proves_nothing() {
        let mut s = StandIn::new();
        assert_eq!(look(&mut s, DOCS), Look::Field);
        s.typed(true);
        s.broke();
        assert_eq!(look(&mut s, DOCS), Look::Field);
    }

    #[test]
    fn a_caret_past_one_ends_it() {
        let mut s = confirmed();
        assert_eq!(look(&mut s, (Some(2), 0, 2)), Look::Field);
        assert_eq!(look(&mut s, DOCS), Look::Field);
    }

    #[test]
    fn a_stand_in_stays_one_through_an_answer_without_text() {
        let mut s = confirmed();
        assert_eq!(look(&mut s, (Some(0), 0, 0)), Look::Compose);
        assert_eq!(look(&mut s, (None, 0, 0)), Look::Compose);
        assert_eq!(look(&mut s, DOCS), Look::Compose);
    }

    #[test]
    fn a_selection_is_left_to_the_field() {
        let mut s = StandIn::new();
        assert_eq!(look(&mut s, (Some(1), 3, 1)), Look::Field);
        s.typed(true);
        assert_eq!(look(&mut s, (Some(1), 3, 1)), Look::Field);
    }
}

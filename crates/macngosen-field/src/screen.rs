//! What a terminal's screen says about hidden input, where the terminal lets it be read. A
//! terminal device tells only of prompts on this machine, and of every tab at once; the line
//! with the caret tells of the prompt the keys go to.

use crate::Answer;

/// What programs show for each key of a password.
const MASKS: [char; 3] = ['*', '•', '●'];

#[derive(Default)]
pub struct Screen {
    /// The line up to the word being typed, and how much of the word it held when first read.
    start: Option<(String, usize)>,
    /// The line has shown what was typed since it began.
    proved: bool,
    prompt: bool,
    shown: bool,
}

impl Screen {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// The line up to the caret, read after the keys of `word` went to the terminal; the last
    /// of them may not show yet.
    pub fn read(&mut self, line: &str, word: &str) {
        self.prompt = line.trim_end_matches(|c: char| MASKS.contains(&c) || c.is_whitespace()).ends_with(':');
        let grown = self.start.as_ref().and_then(|(start, seen)| {
            let typed = line.strip_prefix(start.as_str())?;
            // The line grew by what was typed, and by nothing else.
            Some((word.starts_with(typed), typed.len() > *seen))
        });
        self.proved = !self.prompt && (self.proved || grown == Some((true, true)));
        // A word reopened by Backspace does not grow, but it is there.
        self.shown = self.proved && (grown == Some((true, true)) || !word.is_empty() && line.ends_with(word));
        if word.is_empty() {
            self.start = Some((line.to_owned(), 0));
        } else if !grown.is_some_and(|(follows, _)| follows) {
            // One read cannot tell the word from a prompt that ends the same way: more must show.
            self.start = line.strip_suffix(word).map(|start| (start.to_owned(), word.len()));
        }
    }

    /// Whether the keys typed now are hidden. `None`: the screen does not tell.
    pub fn hides(&self) -> Option<Answer> {
        if self.prompt {
            Some(Answer::Yes)
        } else {
            self.shown.then_some(Answer::No)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(reads: &[(&str, &str)]) -> Option<Answer> {
        let mut screen = Screen::default();
        for (line, word) in reads {
            screen.read(line, word);
        }
        screen.hides()
    }

    #[test]
    fn prompt_that_shows_nothing_hides_input() {
        assert_eq!(after(&[("me@host's password: ", ""), ("me@host's password: ", "b")]), Some(Answer::Yes));
        assert_eq!(after(&[("Password:", "ba")]), Some(Answer::Yes));
        assert_eq!(after(&[("Password: ***", "ban")]), Some(Answer::Yes));
    }

    #[test]
    fn line_that_grows_by_the_word_shows_input() {
        assert_eq!(after(&[("$ echo ", ""), ("$ echo v", "v")]), Some(Answer::No));
        assert_eq!(after(&[("$ echo ", ""), ("$ echo v", "vi")]), Some(Answer::No));
        assert_eq!(after(&[("$ v", "v"), ("$ vi", "vi")]), Some(Answer::No));
        assert_eq!(after(&[("Name: ", ""), ("Name: v", "v")]), Some(Answer::No));
        // Backspace over the end of a word.
        assert_eq!(after(&[("$ ", ""), ("$ viêt", "viêt"), ("$ vieet", ""), ("$ vieet", "vieet")]), Some(Answer::No));
        // The prompt was drawn after the first read.
        assert_eq!(after(&[("", ""), ("$ v", "v"), ("$ vi", "vi")]), Some(Answer::No));
    }

    #[test]
    fn screen_that_proves_neither_leaves_the_question_open() {
        assert_eq!(after(&[]), None);
        assert_eq!(after(&[("$ ", ""), ("$ ", "vi")]), None);
        // A hidden prompt that ends with the letter typed.
        assert_eq!(after(&[("Enter password", "d")]), None);
        assert_eq!(after(&[("Enter password", "d"), ("Enter password", "do")]), None);
        assert_eq!(after(&[("Enter password", ""), ("Enter password", "d")]), None);
        // Shown before, not now.
        assert_eq!(after(&[("$ ", ""), ("$ v", "v"), ("$ v ", ""), ("$ v ", "ba")]), None);
    }
}

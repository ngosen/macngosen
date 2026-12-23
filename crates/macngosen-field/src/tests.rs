use super::*;

/// How a pretend field treats an edit.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    Edits,
    /// Says nothing and changes nothing, as an application that applies late.
    Nothing,
    /// Ignores the range and inserts at the caret.
    InsertOnly,
    /// Makes the edit, but shows it only after the read-back.
    Late,
}

struct Fake {
    text: String,
    takes: Takes,
    secure_input: Answer,
    password: Answer,
    document_access: Answer,
    after: Option<Option<char>>,
    selected: u64,
    distrusted: bool,
    terminal: bool,
    hidden_input: Answer,
    browser: bool,
    /// Text a late application has yet to show.
    coming: Option<String>,
    /// The next key arrives before the application shows a late edit and
    /// before the shell's timer.
    fast_keys: bool,
}

impl Fake {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            takes: Takes::Edits,
            secure_input: Answer::No,
            password: Answer::No,
            document_access: Answer::Yes,
            after: Some(None),
            selected: 0,
            distrusted: false,
            terminal: false,
            hidden_input: Answer::No,
            browser: false,
            coming: None,
            fast_keys: false,
        }
    }

    /// The application shows a late edit, then the shell's timer reads back.
    fn time_passes(&mut self, field: &mut Field, read_back: usize) {
        if let Some(text) = self.coming.take() {
            self.text = text;
        }
        let back = self.last_utf16(read_back);
        field.settle(Some(&back), Some(self.caret()));
    }

    fn caret(&self) -> u64 {
        self.text.encode_utf16().count() as u64
    }

    fn last_utf16(&self, units: usize) -> String {
        let all: Vec<u16> = self.text.encode_utf16().collect();
        String::from_utf16_lossy(&all[all.len().saturating_sub(units)..])
    }

    /// One key, driven the way the shell drives it. Returns the outcome.
    fn key(&mut self, field: &mut Field, key: Key) -> Outcome {
        let before = self.last_utf16(READ_UTF16);
        let reading = Reading {
            secure_input: self.secure_input,
            password: self.password,
            document_access: self.document_access,
            selection: Some((self.caret(), self.selected)),
            before: Some(&before),
            after: self.after,
            distrusted: self.distrusted,
            terminal: self.terminal,
            hidden_input: self.hidden_input,
            browser: self.browser,
        };
        let outcome = field.key(key, &reading);
        let typed = match key {
            Key::Char(c) => c,
            Key::Enter => '\n',
        };
        match &outcome {
            Outcome::Pass => self.text.push(typed),
            Outcome::Replace(edit) => {
                match self.takes {
                    Takes::Edits => {
                        let all: Vec<u16> = self.text.encode_utf16().collect();
                        self.text = String::from_utf16(&all[..all.len() - edit.delete_utf16]).unwrap();
                        self.text.push_str(&edit.insert);
                    }
                    Takes::Nothing => {}
                    Takes::InsertOnly => self.text.push_str(&edit.insert),
                    Takes::Late => {
                        let all: Vec<u16> = self.text.encode_utf16().collect();
                        let mut new = String::from_utf16(&all[..all.len() - edit.delete_utf16]).unwrap();
                        new.push_str(&edit.insert);
                        self.coming = Some(new);
                    }
                }
                let back = self.last_utf16(edit.read_back_utf16);
                let written = field.written(Some(&back), Some(self.caret()));
                if written == Written::Late && !self.fast_keys {
                    self.time_passes(field, edit.read_back_utf16);
                }
                if edit.pass_key {
                    self.text.push(typed);
                }
            }
        }
        outcome
    }

    fn keys(&mut self, field: &mut Field, keys: &str) {
        for c in keys.chars() {
            self.key(field, Key::Char(c));
        }
    }
}

fn typed(start: &str, keys: &str) -> String {
    let (mut field, mut fake) = (Field::new(), Fake::new(start));
    fake.keys(&mut field, keys);
    fake.text
}

#[test]
fn telex_word() {
    assert_eq!(typed("", "vieejt"), "việt");
    assert_eq!(typed("xin ", "chaof banj"), "xin chào bạn");
}

#[test]
fn english_word_comes_back_at_its_end() {
    assert_eq!(typed("", "issue"), "isue");
    assert_eq!(typed("", "issue "), "issue ");
}

#[test]
fn counts_in_utf16_after_an_emoji() {
    assert_eq!(typed("😀 ", "vieejt"), "😀 việt");
    assert_eq!(typed("👨‍👩‍👧 ", "ddi"), "👨‍👩‍👧 đi");
}

#[test]
fn appending_keys_are_left_to_the_application() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    assert_eq!(fake.key(&mut field, Key::Char('v')), Outcome::Pass);
    assert_eq!(fake.key(&mut field, Key::Char('i')), Outcome::Pass);
    assert!(matches!(fake.key(&mut field, Key::Char('s')), Outcome::Replace(_)));
    assert_eq!(fake.text, "ví");
}

#[test]
fn edit_replaces_only_what_differs() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.keys(&mut field, "vie");
    let Outcome::Replace(edit) = fake.key(&mut field, Key::Char('e')) else { panic!("no edit") };
    assert_eq!((edit.delete_utf16, edit.insert.as_str()), (1, "ê"));
}

#[test]
fn unconfirmed_write_bans_until_activated_again() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Nothing;
    fake.keys(&mut field, "as");
    // The key is neither written nor typed again.
    assert_eq!(fake.text, "a");
    assert!(field.banned());
    fake.takes = Takes::Edits;
    fake.keys(&mut field, " as");
    assert_eq!(fake.text, "a as");
    field.activated();
    fake.keys(&mut field, " as");
    assert_eq!(fake.text, "a as á");
}

#[test]
fn field_that_inserts_instead_of_replacing_is_caught() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::InsertOnly;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "aá");
    assert!(field.banned());
}

#[test]
fn no_document_access_means_no_edit() {
    for answer in [Answer::No, Answer::Unknown] {
        let (mut field, mut fake) = (Field::new(), Fake::new(""));
        fake.document_access = answer;
        fake.keys(&mut field, "as");
        assert_eq!(fake.text, "as");
        assert!(!field.banned());
    }
}

#[test]
fn secure_input_passes_keys_without_a_ban() {
    for answer in [Answer::Yes, Answer::Unknown] {
        let (mut field, mut fake) = (Field::new(), Fake::new(""));
        fake.secure_input = answer;
        fake.keys(&mut field, "as");
        assert_eq!(fake.text, "as");
        assert!(!field.banned());
        fake.secure_input = Answer::No;
        fake.keys(&mut field, " as");
        assert_eq!(fake.text, "as á");
    }
}

#[test]
fn password_signal_bans_even_after_the_field_shows_its_text() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.password = Answer::Yes;
    fake.keys(&mut field, "as");
    fake.password = Answer::No;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "asas");
    assert!(field.banned());
}

#[test]
fn unknown_password_answer_passes_keys_without_a_ban() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.password = Answer::Unknown;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert!(!field.banned());
}

#[test]
fn unreadable_field_passes_keys() {
    let mut field = Field::new();
    let base = Reading {
        secure_input: Answer::No,
        password: Answer::No,
        document_access: Answer::Yes,
        selection: Some((1, 0)),
        before: Some("a"),
        after: Some(None),
        distrusted: false,
        terminal: false,
        hidden_input: Answer::No,
        browser: false,
    };
    assert!(matches!(field.key(Key::Char('s'), &base), Outcome::Replace(_)));
    for reading in [
        Reading { selection: None, ..base },
        Reading { before: None, ..base },
        Reading { after: None, ..base },
        Reading { selection: Some((1, 2)), ..base },
        Reading { after: Some(Some('b')), ..base },
        Reading { after: Some(Some('\u{301}')), ..base },
        // More text than there is room for before the caret.
        Reading { selection: Some((0, 0)), ..base },
    ] {
        let mut field = Field::new();
        assert_eq!(field.key(Key::Char('s'), &reading), Outcome::Pass, "{reading:?}");
        assert!(!field.banned());
    }
}

#[test]
fn mark_with_no_letter_of_the_word_under_it() {
    assert_eq!(typed("x \u{301}", "as"), "x \u{301}as");
}

#[test]
fn identical_word_elsewhere_is_another_word() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.keys(&mut field, "ma");
    // The caret now stands after another "ma".
    fake.text = "con ma".to_owned();
    field.moved();
    fake.keys(&mut field, "s");
    assert_eq!(fake.text, "con má");
}

#[test]
fn enter_brings_an_english_word_back_and_still_reaches_the_application() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.keys(&mut field, "issue");
    let Outcome::Replace(edit) = fake.key(&mut field, Key::Enter) else { panic!("no edit") };
    assert!(edit.pass_key);
    assert_eq!(fake.text, "issue\n");
}

#[test]
fn written_without_an_edit_pending_bans() {
    let mut field = Field::new();
    assert_eq!(field.written(Some("a"), Some(1)), Written::Unconfirmed);
    assert!(field.banned());
}

#[test]
fn password_field_that_holds_secure_input_is_banned_after_it_lets_go() {
    // A web password field turns Secure Input on; "show password" turns it
    // off again while the caret stays in the same field.
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.secure_input = Answer::Yes;
    fake.password = Answer::Yes;
    fake.keys(&mut field, "as");
    fake.secure_input = Answer::No;
    fake.password = Answer::No;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "asas");
    assert!(field.banned());
}

#[test]
fn password_seen_between_keys_bans() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    field.password_seen();
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    field.activated();
    fake.keys(&mut field, " as");
    assert_eq!(fake.text, "as á");
}

#[test]
fn refusal_names_the_row_that_stopped_the_key() {
    let (mut field, mut fake) = (Field::new(), Fake::new("a"));
    fake.key(&mut field, Key::Char('s'));
    assert_eq!(field.refusal(), None);
    fake.document_access = Answer::No;
    fake.key(&mut field, Key::Char('s'));
    assert_eq!(field.refusal(), Some(Refusal::NoDocumentAccess));
    fake.document_access = Answer::Yes;
    fake.secure_input = Answer::Yes;
    fake.key(&mut field, Key::Char('s'));
    assert_eq!(field.refusal(), Some(Refusal::SecureInput));
    fake.after = None;
    fake.secure_input = Answer::No;
    fake.key(&mut field, Key::Char('s'));
    assert_eq!(field.refusal(), Some(Refusal::TextAfterUnreadable));
}

#[test]
fn late_application_is_confirmed_by_the_timer() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Late;
    fake.keys(&mut field, "vieejt as");
    assert_eq!(fake.text, "việt á");
    assert!(!field.banned());
}

#[test]
fn late_application_is_confirmed_by_the_next_key() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    // Shown by the time the next key comes, with no timer in between.
    fake.text = fake.coming.take().unwrap();
    fake.keys(&mut field, " as");
    assert_eq!(fake.coming.take().as_deref(), Some("á á"));
    assert!(!field.banned());
}

#[test]
fn key_before_a_late_edit_shows_is_passed_and_nothing_is_typed_twice() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "a");
    assert_eq!(fake.key(&mut field, Key::Char('s')), Outcome::Pass);
    assert_eq!(field.refusal(), Some(Refusal::EditPending));
    assert!(!field.banned());
}

#[test]
fn edit_that_never_shows_bans_when_the_timer_reads_back() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Nothing;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    assert!(!field.banned());
    fake.time_passes(&mut field, 1);
    assert!(field.banned());
    assert_eq!(fake.text, "a");
}

#[test]
fn timer_after_the_edit_was_confirmed_changes_nothing() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.keys(&mut field, "as");
    field.settle(Some("something else"), Some(9));
    assert!(!field.banned());
}

#[test]
fn distrusted_application_gets_no_edit() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.distrusted = true;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert_eq!(field.refusal(), Some(Refusal::Distrusted));
    assert!(!field.banned());
}

#[test]
fn backspace_before_the_timer_does_not_ban_a_late_edit() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    fake.text = fake.coming.take().unwrap();
    // Backspace is typed by the application, then the timer reads back.
    fake.text.pop();
    field.erased();
    fake.time_passes(&mut field, 1);
    assert!(!field.banned());
}

/// A terminal at a password prompt: Secure Input held by the terminal.
fn prompt(fake: &mut Fake, on: bool) {
    fake.secure_input = if on { Answer::Yes } else { Answer::No };
    fake.password = fake.secure_input;
    fake.text.clear();
}

#[test]
fn in_a_terminal_the_password_ban_ends_with_the_prompt() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.terminal = true;
    prompt(&mut fake, true);
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert!(field.banned());
    // The prompt is answered; the next line is a command line.
    prompt(&mut fake, false);
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "á");
    assert!(!field.banned());
}

#[test]
fn in_a_terminal_a_prompt_seen_between_keys_ends_the_same_way() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.terminal = true;
    field.password_seen();
    assert!(field.banned());
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "á");
}

#[test]
fn outside_a_terminal_a_prompt_seen_between_keys_stays() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    field.password_seen();
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert!(field.banned());
}

#[test]
fn in_a_terminal_an_unconfirmed_edit_still_bans_for_the_session() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.terminal = true;
    fake.takes = Takes::Nothing;
    fake.keys(&mut field, "as");
    assert!(field.banned());
    // A prompt that comes and goes lifts only its own ban.
    fake.takes = Takes::Edits;
    prompt(&mut fake, true);
    fake.keys(&mut field, "a");
    prompt(&mut fake, false);
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert!(field.banned());
}

#[test]
fn a_terminal_hiding_input_is_left_alone_without_a_ban() {
    for hidden in [Answer::Yes, Answer::Unknown] {
        let mut field = Field::new();
        let mut fake = Fake::new("");
        fake.terminal = true;
        fake.hidden_input = hidden;
        fake.keys(&mut field, "as");
        assert_eq!(fake.text, "as");
        assert_eq!(field.refusal(), Some(Refusal::HiddenInput));
        assert!(!field.banned());
        fake.hidden_input = Answer::No;
        fake.text.clear();
        fake.keys(&mut field, "as");
        assert_eq!(fake.text, "á");
    }
}

#[test]
fn in_a_browser_no_answer_after_the_caret_is_the_end_of_the_text() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.browser = true;
    fake.after = None;
    fake.keys(&mut field, "vieejt");
    assert_eq!(fake.text, "việt");
}

#[test]
fn outside_a_browser_no_answer_after_the_caret_is_left_alone() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.after = None;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert_eq!(field.refusal(), Some(Refusal::TextAfterUnreadable));
}

#[test]
fn in_a_browser_a_letter_after_the_caret_still_stops_the_edit() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.browser = true;
    fake.after = Some(Some('d'));
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert_eq!(field.refusal(), Some(Refusal::InsideWord));
}

#[test]
fn in_a_browser_the_password_ban_ends_in_an_empty_field() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.browser = true;
    fake.after = None;
    field.password_seen();
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "á");
    assert!(!field.banned());
}

#[test]
fn in_a_browser_a_shown_password_keeps_the_ban() {
    let mut field = Field::new();
    // "Show password": the field holds what was typed so far.
    let mut fake = Fake::new("ban");
    fake.browser = true;
    fake.after = None;
    field.password_seen();
    fake.keys(&mut field, "j as");
    assert_eq!(fake.text, "banj as");
    assert!(field.banned());
}

#[test]
fn in_a_browser_an_empty_password_field_keeps_the_ban() {
    for (password, secure) in [(Answer::Yes, Answer::Yes), (Answer::No, Answer::Yes), (Answer::Unknown, Answer::No)] {
        let mut field = Field::new();
        let mut fake = Fake::new("");
        fake.browser = true;
        fake.after = None;
        fake.password = password;
        fake.secure_input = secure;
        field.password_seen();
        fake.keys(&mut field, "as");
        assert_eq!(fake.text, "as");
        assert!(field.banned());
    }
}

#[test]
fn in_a_browser_an_unconfirmed_edit_still_bans_in_an_empty_field() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    fake.browser = true;
    fake.after = None;
    fake.takes = Takes::Nothing;
    fake.keys(&mut field, "as");
    assert!(field.banned());
    fake.takes = Takes::Edits;
    fake.text.clear();
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
}

#[test]
fn outside_a_browser_an_empty_field_keeps_the_password_ban() {
    let mut field = Field::new();
    let mut fake = Fake::new("");
    field.password_seen();
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "as");
    assert!(field.banned());
}

#[test]
fn late_application_gets_the_english_word_back_at_the_space() {
    for fast in [false, true] {
        let (mut field, mut fake) = (Field::new(), Fake::new(""));
        fake.takes = Takes::Late;
        fake.fast_keys = fast;
        for c in "issue ".chars() {
            // Shown by the time the next key comes.
            if let Some(text) = fake.coming.take() {
                fake.text = text;
            }
            fake.key(&mut field, Key::Char(c));
        }
        if let Some(text) = fake.coming.take() {
            fake.text = text;
        }
        assert_eq!(fake.text, "issue ", "fast keys: {fast}");
    }
}

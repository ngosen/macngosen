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
    lagging: bool,
    /// What the application says its text is at the next key, when that
    /// is not what it holds.
    reports: Option<String>,
    /// The next key comes after a pause.
    paused: bool,
    /// The application answers with the text as it was before an edit
    /// until a key goes through to it.
    keeps_old_answer: bool,
    /// The shell does not know the application behaves so.
    not_told: bool,
    old_answer: Option<String>,
    /// Text a late application has yet to show.
    coming: Option<String>,
    /// The next key arrives before the application shows a late edit and
    /// before the shell's timer.
    fast_keys: bool,
    /// The box is a browser's address bar.
    address_bar: bool,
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
            lagging: false,
            reports: None,
            paused: false,
            keeps_old_answer: false,
            not_told: false,
            old_answer: None,
            coming: None,
            fast_keys: false,
            address_bar: false,
        }
    }

    /// The application shows a late edit, then the shell's timer reads back.
    fn time_passes(&mut self, field: &mut Field, read_back: usize) {
        if let Some(text) = self.coming.take() {
            self.text = text;
        }
        let back = self.last_utf16(read_back);
        field.settle(field.edit_serial(), Some(&back), Some(self.caret()));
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
        let stale = self.reports.take().or_else(|| self.old_answer.clone());
        let before = stale.clone().unwrap_or_else(|| self.last_utf16(READ_UTF16));
        let caret = stale.as_ref().map_or(self.caret(), |s| s.encode_utf16().count() as u64);
        let reading = Reading {
            secure_input: self.secure_input,
            password: self.password,
            document_access: self.document_access,
            selection: Some((caret, self.selected)),
            before: Some(&before),
            after: self.after,
            distrusted: self.distrusted,
            terminal: self.terminal,
            hidden_input: self.hidden_input,
            browser: self.browser,
            lagging: self.lagging,
            idle: std::mem::take(&mut self.paused),
            keeps_old_answer: self.keeps_old_answer && !self.not_told,
            address_bar: self.address_bar,
            shift: false,
        };
        let outcome = field.key(key, &reading);
        let typed = match key {
            Key::Char(c) => c,
            Key::Enter => '\n',
        };
        match &outcome {
            Outcome::Pass => {
                self.text.push(typed);
                // A key that goes through renews the answers.
                self.old_answer = None;
            }
            Outcome::Replace(edit) => {
                // Left behind, the suggestion would become text.
                assert_eq!(edit.delete_after_utf16 as u64, self.selected);
                self.selected = 0;
                if self.keeps_old_answer && self.old_answer.is_none() {
                    self.old_answer = Some(self.text.clone());
                }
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
                let (back, at) = match &self.old_answer {
                    Some(old) => (old.clone(), old.encode_utf16().count() as u64),
                    None => (self.last_utf16(edit.read_back_utf16), self.caret()),
                };
                let written = field.written(Some(&back), Some(at));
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
        lagging: false,
        idle: false,
        keeps_old_answer: false,
        address_bar: false,
        shift: false,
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
    field.settle(field.edit_serial(), Some("something else"), Some(9));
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

fn lagging(start: &str) -> (Field, Fake) {
    let mut fake = Fake::new(start);
    fake.lagging = true;
    fake.browser = true;
    fake.after = None;
    (Field::new(), fake)
}

#[test]
fn lagging_a_word_typed_from_its_start_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "vieejt as");
    assert_eq!(fake.text, "việt á");
}

#[test]
fn lagging_a_word_already_in_the_field_is_left_alone() {
    let (mut field, mut fake) = lagging("vie");
    fake.keys(&mut field, "ejt");
    assert_eq!(fake.text, "vieejt");
    assert_eq!(field.refusal(), Some(Refusal::Mismatch));
}

#[test]
fn lagging_marks_return_with_the_next_word() {
    let (mut field, mut fake) = lagging("vie");
    fake.keys(&mut field, "ejt as");
    assert_eq!(fake.text, "vieejt á");
}

#[test]
fn lagging_a_stale_answer_after_the_page_empties_the_field_costs_one_word() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "chaof");
    assert_eq!(fake.text, "chào");
    // The page empties the field; the application still describes the old
    // text at the next key.
    fake.text.clear();
    fake.reports = Some("chào".to_owned());
    fake.keys(&mut field, "banj as");
    assert_eq!(fake.text, "banj á");
}

#[test]
fn lagging_a_key_that_may_move_the_caret_ends_the_word() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "vie");
    field.moved();
    fake.keys(&mut field, "ejt as");
    assert_eq!(fake.text, "vieejt á");
}

#[test]
fn lagging_backspace_is_followed() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "vieet");
    for _ in 0..2 {
        fake.text.pop();
        field.erased();
    }
    fake.keys(&mut field, "eejt");
    assert_eq!(fake.text, "việt");
}

#[test]
fn lagging_an_application_that_shows_edits_late_still_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.takes = Takes::Late;
    fake.keys(&mut field, "vieejt as");
    assert_eq!(fake.text, "việt á");
    assert!(!field.banned());
}

#[test]
fn lagging_the_english_word_comes_back_at_the_space() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "issue baf");
    assert_eq!(fake.text, "issue bà");
}

#[test]
fn lagging_the_first_key_after_a_pause_never_edits() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "chao");
    fake.paused = true;
    fake.keys(&mut field, "s");
    assert_eq!(fake.text, "chaos");
    assert_eq!(field.refusal(), Some(Refusal::Mismatch));
    fake.keys(&mut field, " as");
    assert_eq!(fake.text, "chaos á");
}

#[test]
fn lagging_a_field_emptied_during_a_pause_does_not_swallow_the_next_key() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "banj as");
    assert_eq!(fake.text, "bạn á");
    // The page empties the field without a key; the old text is still
    // described, and x would put a mark on its last word.
    fake.text.clear();
    fake.reports = Some("bạn á".to_owned());
    fake.paused = true;
    fake.keys(&mut field, "xin chaof");
    assert_eq!(fake.text, "xin chào");
}

#[test]
fn lagging_a_pause_before_a_key_that_changes_nothing_keeps_the_word() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "vi");
    fake.paused = true;
    fake.keys(&mut field, "eejt");
    assert_eq!(fake.text, "việt");
}

#[test]
fn lagging_the_first_word_after_the_page_changes_the_field_gets_marks() {
    let (mut field, mut fake) = lagging("ab csd");
    // The page empties the field during a pause; the first key is still
    // answered with the old text, the second with the new.
    fake.text.clear();
    fake.reports = Some("ab csd".to_owned());
    fake.paused = true;
    fake.keys(&mut field, "vieejt");
    assert_eq!(fake.text, "việt");
}

#[test]
fn lagging_a_key_after_a_pause_behind_an_old_word_starts_nothing() {
    let (mut field, mut fake) = lagging("vie");
    fake.paused = true;
    fake.keys(&mut field, "ejt as");
    assert_eq!(fake.text, "vieejt á");
}

#[test]
fn lagging_a_new_word_after_the_field_is_emptied_behind_a_finished_word_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "vieejt");
    assert_eq!(fake.text, "việt");
    // Sent with a click: the page empties the field, and the first key is
    // answered with the old text, which is the very word remembered.
    fake.text.clear();
    fake.reports = Some("việt".to_owned());
    fake.paused = true;
    fake.keys(&mut field, "chaof");
    assert_eq!(fake.text, "chào");
}

#[test]
fn lagging_a_new_word_gets_marks_when_the_old_answer_is_refused() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "iss");
    assert_eq!(fake.text, "is");
    fake.text.clear();
    fake.reports = Some("is".to_owned());
    fake.paused = true;
    fake.keys(&mut field, "vieejt");
    assert_eq!(fake.text, "việt");
}

#[test]
fn lagging_a_password_ban_ends_with_a_word_that_starts_an_empty_field() {
    let (mut field, mut fake) = lagging("");
    field.password_seen();
    // The first key in the new, empty field is answered with nothing new.
    fake.reports = Some("x".to_owned());
    fake.paused = true;
    fake.keys(&mut field, "vieejt as");
    assert_eq!(fake.text, "việt á");
}

#[test]
fn lagging_a_password_ban_stays_in_a_field_that_holds_text() {
    let (mut field, mut fake) = lagging("banj");
    field.password_seen();
    fake.paused = true;
    fake.keys(&mut field, " as");
    assert_eq!(fake.text, "banj as");
    assert!(field.banned());
}

#[test]
fn timer_of_an_earlier_late_edit_does_not_judge_the_next_one() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    fake.text = fake.coming.take().unwrap();
    let first = field.edit_serial();
    // The next key comes before the first edit's timer.
    fake.keys(&mut field, "s");
    fake.text = fake.coming.take().unwrap();
    assert_eq!(fake.text, "as");
    // The first edit's timer reads the one unit it asked for.
    assert!(field.settle(first, Some("s"), Some(2)));
    assert!(!field.banned());
    assert!(field.settle(field.edit_serial(), Some("as"), Some(2)));
    assert!(!field.banned());
}

#[test]
fn timer_of_a_late_edit_that_never_showed_still_bans() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    assert!(!field.settle(field.edit_serial(), Some("s"), Some(2)));
    assert!(field.banned());
}

#[test]
fn lagging_a_password_ban_stays_when_a_new_word_follows_other_text() {
    let (mut field, mut fake) = lagging("xyz ");
    field.password_seen();
    fake.paused = true;
    fake.keys(&mut field, "as");
    assert_eq!(fake.text, "xyz as");
    assert!(field.banned());
}

#[test]
fn lagging_a_word_right_after_enter_moves_to_another_cell_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "tieengs");
    fake.key(&mut field, Key::Enter);
    // A spreadsheet: Enter moves on, and the first key in the new cell is
    // answered with the old one.
    fake.text.clear();
    fake.reports = Some("tiếng".to_owned());
    fake.keys(&mut field, "vieetj");
    assert_eq!(fake.text, "việt");
}

#[test]
fn lagging_a_word_right_after_a_key_that_moves_to_another_cell_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "tieengs");
    field.moved();
    fake.text.clear();
    fake.reports = Some("tiếng".to_owned());
    fake.keys(&mut field, "vieetj");
    assert_eq!(fake.text, "việt");
}

#[test]
fn lagging_a_word_after_enter_in_the_same_text_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "chaof");
    fake.key(&mut field, Key::Enter);
    fake.keys(&mut field, "banj");
    assert_eq!(fake.text, "chào\nbạn");
}

#[test]
fn lagging_a_completion_offered_for_the_first_letters_does_not_cost_the_word() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "t");
    // The page offers the rest of a word as selected text, then drops it.
    fake.selected = 4;
    fake.keys(&mut field, "i");
    fake.selected = 0;
    fake.keys(&mut field, "eengs");
    assert_eq!(fake.text, "tiếng");
}

#[test]
fn lagging_backspace_over_the_space_reopens_the_word() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "toan ");
    fake.text.pop();
    field.erased();
    fake.keys(&mut field, "s");
    assert_eq!(fake.text, "toán");
}

#[test]
fn lagging_a_word_after_backspace_empties_text_not_typed_here_gets_marks() {
    // An address bar: its old text is selected and erased, then a word is typed.
    let (mut field, mut fake) = lagging("x");
    fake.text.pop();
    field.erased();
    fake.keys(&mut field, "tieengs vieetj");
    assert_eq!(fake.text, "tiếng việt");
}

#[test]
fn lagging_a_word_after_one_backspace_erases_everything_typed_gets_marks() {
    // The address bar again: what was typed is selected and erased at once.
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "tieengs vieetj");
    fake.text.clear();
    field.erased();
    fake.keys(&mut field, "tieengs vieetj");
    assert_eq!(fake.text, "tiếng việt");
}

#[test]
fn lagging_enter_brings_an_english_word_back() {
    // A search typed into an address bar: one word, then Return.
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "issue");
    assert_eq!(fake.text, "isue");
    fake.key(&mut field, Key::Enter);
    assert_eq!(fake.text, "issue\n");
    assert!(!field.banned());
}

#[test]
fn lagging_enter_leaves_a_word_not_typed_here_alone() {
    let (mut field, mut fake) = lagging("isue");
    fake.key(&mut field, Key::Enter);
    assert_eq!(fake.text, "isue\n");
}

#[test]
fn lagging_a_word_after_enter_brought_a_word_back_gets_marks() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "issue");
    fake.key(&mut field, Key::Enter);
    fake.keys(&mut field, "vieetj");
    assert_eq!(fake.text, "issue\nviệt");
    assert!(!field.banned());
}

#[test]
fn lagging_a_letter_after_backspace_inside_a_word_not_typed_here_edits_nothing() {
    let (mut field, mut fake) = lagging("toanx");
    fake.text.pop();
    field.erased();
    fake.keys(&mut field, "s as");
    assert_eq!(fake.text, "toans á");
}

#[test]
fn lagging_backspace_twice_over_a_space_gives_the_word_up() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "ab toan  ");
    for _ in 0..2 {
        fake.text.pop();
        field.erased();
    }
    fake.keys(&mut field, "s");
    assert_eq!(fake.text, "ab toans");
}

#[test]
fn lagging_an_edit_not_reported_before_the_next_key_is_not_a_ban() {
    let (mut field, mut fake) = lagging("");
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.keys(&mut field, "as");
    // The timer reads the old text: this application renews its answers
    // only when a key goes through.
    assert!(field.settle(field.edit_serial(), Some("as"), Some(2)));
    assert!(!field.banned());
    fake.text = fake.coming.take().unwrap();
    fake.keys(&mut field, " as");
    fake.text = fake.coming.take().unwrap();
    assert_eq!(fake.text, "á á");
}

fn keeps_old(start: &str) -> (Field, Fake) {
    let (field, mut fake) = lagging(start);
    fake.keeps_old_answer = true;
    fake.fast_keys = true;
    (field, fake)
}

#[test]
fn old_answer_two_edits_in_a_row_build_on_each_other() {
    let (mut field, mut fake) = keeps_old("");
    fake.keys(&mut field, "tieengs");
    assert_eq!(fake.text, "tiếng");
}

#[test]
fn old_answer_an_edit_that_shortens_the_word_is_followed() {
    let (mut field, mut fake) = keeps_old("");
    fake.keys(&mut field, "ddaay as");
    assert_eq!(fake.text, "đây á");
}

#[test]
fn old_answer_the_english_word_comes_back() {
    let (mut field, mut fake) = keeps_old("");
    fake.keys(&mut field, "issue ");
    assert_eq!(fake.text, "issue ");
}

#[test]
fn old_answer_a_pause_after_enter_holds_back_one_key_only() {
    for paused in [false, true] {
        let (mut field, mut fake) = keeps_old("");
        fake.keys(&mut field, "as");
        fake.key(&mut field, Key::Enter);
        fake.paused = paused;
        fake.keys(&mut field, "ddaay laf");
        assert_eq!(fake.text, "á\nđây là", "paused {paused}");
    }
}

#[test]
fn old_answer_backspace_renews_the_answer() {
    let (mut field, mut fake) = keeps_old("");
    fake.keys(&mut field, "vieet");
    for _ in 0..2 {
        fake.text.pop();
        fake.old_answer = None;
        field.erased();
    }
    fake.keys(&mut field, "eejt");
    assert_eq!(fake.text, "việt");
}

#[test]
fn old_answer_an_application_that_drops_edits_is_banned_after_some_keys() {
    let (mut field, mut fake) = keeps_old("");
    fake.takes = Takes::Nothing;
    // Two edits are dropped; b goes through and renews the answer. The edits may still be on
    // their way: keys are typed as they are for a while, then nothing is edited any more.
    fake.keys(&mut field, "asfbc");
    assert!(!field.banned());
    fake.keys(&mut field, "defghijklmno");
    assert!(field.banned());
    assert_eq!(fake.text, "abcdefghijklmno");
}

#[test]
fn old_answer_is_not_trusted_without_the_flag() {
    let (mut field, mut fake) = keeps_old("");
    fake.not_told = true;
    fake.keys(&mut field, "tieengs");
    // Nothing is built on an edit the answers do not show: the letters go through, and the tone
    // is written once the answer shows them.
    assert_eq!(fake.text, "tiếng");
}

/// An address bar that offers the rest of an address as selected text.
fn bar() -> (Field, Fake) {
    let (field, mut fake) = lagging("");
    fake.address_bar = true;
    (field, fake)
}

/// Types `first` into an empty bar, `offered` while a suggestion is
/// selected, and `rest` once it is gone.
fn through_a_suggestion(first: &str, offered: &str, rest: &str) -> String {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, first);
    fake.selected = 9;
    fake.keys(&mut field, offered);
    fake.selected = 0;
    fake.keys(&mut field, rest);
    assert!(!field.banned());
    fake.text
}

#[test]
fn bar_a_word_typed_through_a_suggestion_catches_up() {
    assert_eq!(through_a_suggestion("t", "iee", "ngs"), "tiếng");
    assert_eq!(through_a_suggestion("t", "iee", "ngs vieetj"), "tiếng việt");
}

#[test]
fn bar_a_space_on_a_suggestion_ends_the_word_with_its_marks() {
    let ended = |keys: &str| {
        let (mut field, mut fake) = bar();
        fake.keys(&mut field, &keys[..1]);
        fake.selected = 9;
        fake.keys(&mut field, &keys[1..]);
        assert!(!field.banned());
        fake.text
    };
    assert_eq!(ended("as "), "á ");
    assert_eq!(ended("tieengs "), "tiếng ");
    assert_eq!(ended("issue "), "issue ");
    assert_eq!(ended("ass "), "as ");
}

#[test]
fn bar_only_a_space_gives_up_the_suggestion() {
    // Enter opens the address offered for "goo"; a dot goes on typing one.
    for key in [Key::Enter, Key::Char('.'), Key::Char('g')] {
        let (mut field, mut fake) = bar();
        fake.keys(&mut field, "g");
        fake.selected = 9;
        fake.keys(&mut field, "oo");
        assert_eq!(fake.key(&mut field, key), Outcome::Pass);
    }
}

#[test]
fn a_space_on_a_selection_in_a_page_edits_nothing() {
    let (mut field, mut fake) = bar();
    fake.address_bar = false;
    fake.keys(&mut field, "a");
    fake.selected = 9;
    fake.keys(&mut field, "s ");
    assert_eq!(fake.text, "as ");
}

#[test]
fn bar_a_word_edited_twice_catches_up() {
    assert_eq!(through_a_suggestion("d", "d", "ieenj"), "điện");
    assert_eq!(through_a_suggestion("d", "dos", " "), "đó ");
    assert_eq!(through_a_suggestion("D", "D", "UWOWNGF"), "ĐƯỜNG");
}

#[test]
fn bar_a_key_that_takes_a_mark_back_is_not_typed_twice() {
    assert_eq!(through_a_suggestion("a", "s", "s"), "as");
    assert_eq!(through_a_suggestion("a", "s", "s "), "as ");
    assert_eq!(through_a_suggestion("d", "d", "d"), "dd");
    assert_eq!(through_a_suggestion("o", "f", "f"), "of");
}

#[test]
fn bar_an_english_word_typed_through_a_suggestion_stays_whole() {
    assert_eq!(through_a_suggestion("i", "ss", "ue "), "issue ");
    assert_eq!(through_a_suggestion("i", "s", "sue "), "issue ");
    assert_eq!(through_a_suggestion("l", "e", "ss "), "less ");
    assert_eq!(through_a_suggestion("p", "o", "ssible "), "possible ");
    assert_eq!(through_a_suggestion("p", "oss", "ible "), "possible ");
}

#[test]
fn bar_enter_catches_up_before_the_search() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "b");
    fake.selected = 9;
    fake.keys(&mut field, "anj");
    fake.selected = 0;
    fake.key(&mut field, Key::Enter);
    assert_eq!(fake.text, "bạn\n");

    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "i");
    fake.selected = 9;
    fake.keys(&mut field, "ss");
    fake.selected = 0;
    fake.keys(&mut field, "ue");
    fake.key(&mut field, Key::Enter);
    assert_eq!(fake.text, "issue\n");
    assert!(!field.banned());
}

#[test]
fn bar_a_suggestion_that_comes_back_does_not_cost_the_word() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "ie");
    fake.selected = 0;
    fake.keys(&mut field, "e");
    assert_eq!(fake.text, "tiê");
    fake.selected = 3;
    fake.keys(&mut field, "ngs");
    fake.selected = 0;
    fake.keys(&mut field, " ");
    assert_eq!(fake.text, "tiếng ");
    assert!(!field.banned());
}

#[test]
fn bar_no_letter_edits_while_the_suggestion_is_selected() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "a");
    fake.selected = 9;
    assert_eq!(fake.key(&mut field, Key::Char('s')), Outcome::Pass);
    assert_eq!(fake.text, "as");
    assert!(matches!(fake.key(&mut field, Key::Char(' ')), Outcome::Replace(_)));
    fake.keys(&mut field, "banj ");
    assert_eq!(fake.text, "á bạn ");
}

#[test]
fn a_page_field_does_not_catch_up() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    assert_eq!(fake.key(&mut field, Key::Char('n')), Outcome::Pass);
    assert_eq!(fake.text, "tieen");
}

#[test]
fn bar_a_caret_that_is_not_where_the_keys_left_it_ends_the_catch_up() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    // The same word, elsewhere: the selection was put there without a key.
    fake.reports = Some("xyz tiee".to_owned());
    assert_eq!(fake.key(&mut field, Key::Char('n')), Outcome::Pass);
    assert_eq!(fake.key(&mut field, Key::Char('g')), Outcome::Pass);
    assert_eq!(fake.text, "tieeng");
}

#[test]
fn bar_backspace_ends_the_catch_up() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    fake.text.pop();
    field.erased();
    assert_eq!(fake.key(&mut field, Key::Char('n')), Outcome::Pass);
    assert_eq!(fake.text, "tien");
}

#[test]
fn bar_a_pause_ends_the_catch_up() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    fake.paused = true;
    assert_eq!(fake.key(&mut field, Key::Char('n')), Outcome::Pass);
    assert_eq!(fake.key(&mut field, Key::Char('g')), Outcome::Pass);
    assert_eq!(fake.text, "tieeng");
}

#[test]
fn bar_a_password_seen_ends_the_catch_up() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    field.password_seen();
    fake.keys(&mut field, "ngs ");
    assert_eq!(fake.text, "tieengs ");
}

#[test]
fn bar_a_moved_caret_ends_the_catch_up() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    field.moved();
    assert_eq!(fake.key(&mut field, Key::Char('n')), Outcome::Pass);
    assert_eq!(fake.text, "tieen");
}

#[test]
fn bar_enter_at_another_caret_edits_nothing() {
    let (mut field, mut fake) = lagging("banj ");
    fake.address_bar = true;
    fake.keys(&mut field, "b");
    fake.selected = 9;
    fake.keys(&mut field, "anj");
    fake.selected = 0;
    // A click put the caret after the same word, earlier in the bar.
    fake.reports = Some("banj".to_owned());
    assert_eq!(fake.key(&mut field, Key::Enter), Outcome::Pass);
}

#[test]
fn lagging_a_first_letter_does_not_outlive_a_moved_caret() {
    let (mut field, mut fake) = lagging("q a");
    fake.address_bar = true;
    // Typed after the q: the answer does not end with a word typed here.
    fake.reports = Some("q".to_owned());
    fake.key(&mut field, Key::Char('a'));
    fake.text = "qa a".to_owned();
    field.moved();
    assert_eq!(fake.key(&mut field, Key::Char('n')), Outcome::Pass);
    fake.selected = 9;
    assert_eq!(fake.key(&mut field, Key::Char('j')), Outcome::Pass);
    fake.selected = 0;
    assert_eq!(fake.key(&mut field, Key::Char(' ')), Outcome::Pass);
    assert_eq!(fake.text, "qa anj ");
}

#[test]
fn bar_a_word_after_other_text_keeps_its_keys_to_its_end() {
    let (mut field, mut fake) = lagging("x ");
    fake.address_bar = true;
    fake.keys(&mut field, "i");
    fake.selected = 9;
    fake.keys(&mut field, "s");
    fake.selected = 0;
    fake.keys(&mut field, "sue ");
    assert_eq!(fake.text, "x issue ");

    let (mut field, mut fake) = lagging("x ");
    fake.address_bar = true;
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "iee");
    fake.selected = 0;
    fake.keys(&mut field, "ngs ");
    assert_eq!(fake.text, "x tiếng ");
    assert!(!field.banned());
}

#[test]
fn bar_a_selection_met_right_after_a_pause_starts_no_catch_up() {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, "a");
    fake.paused = true;
    fake.selected = 9;
    fake.keys(&mut field, "s");
    fake.selected = 0;
    assert_eq!(fake.key(&mut field, Key::Char(' ')), Outcome::Pass);
    assert_eq!(fake.text, "as ");
}

/// "issue" typed and its Enter made into an edit that the application has yet to show.
fn enter_edit_on_its_way() -> (Fake, Field, usize) {
    let mut fake = Fake::new("");
    let mut field = Field::new();
    for ch in "issue".chars() {
        fake.key(&mut field, Key::Char(ch));
    }
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    let Outcome::Replace(edit) = fake.key(&mut field, Key::Enter) else { panic!("no edit") };
    (fake, field, edit.read_back_utf16)
}

#[test]
fn an_edit_seen_early_outlives_a_field_emptied_right_after() {
    let mut fake = Fake::new("");
    let mut field = Field::new();
    fake.key(&mut field, Key::Char('a'));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.key(&mut field, Key::Char('s'));
    let serial = field.edit_serial();
    assert!(!field.peek(serial, Some("a"), Some(1)), "not shown yet");
    assert!(field.peek(serial, Some("á"), Some(1)));
    assert!(field.settle(serial, Some(""), Some(0)));
    assert!(!field.banned());
}

#[test]
fn a_look_that_shows_nothing_new_leaves_the_last_word_to_the_timer() {
    let mut fake = Fake::new("");
    let mut field = Field::new();
    fake.key(&mut field, Key::Char('a'));
    fake.takes = Takes::Late;
    fake.fast_keys = true;
    fake.key(&mut field, Key::Char('s'));
    let serial = field.edit_serial();
    assert!(!field.peek(serial, Some("a"), Some(1)));
    assert!(!field.banned());
    assert!(!field.settle(serial, Some("a"), Some(1)));
    assert!(field.banned());
}

#[test]
fn an_edit_at_enter_counts_as_shown_with_the_line_end_after_it() {
    let (_, mut field, units) = enter_edit_on_its_way();
    assert_eq!(units, 5);
    assert!(field.peek(field.edit_serial(), Some("ssue\n"), Some(6)));
    assert!(!field.banned());
}

#[test]
fn a_field_emptied_by_its_enter_is_not_a_lost_edit() {
    let (_, mut field, _) = enter_edit_on_its_way();
    assert!(field.settle(field.edit_serial(), Some(""), Some(0)));
    assert!(!field.banned());
}

#[test]
fn an_edit_at_enter_that_left_the_old_word_is_lost() {
    let (_, mut field, _) = enter_edit_on_its_way();
    assert!(!field.settle(field.edit_serial(), Some("isue\n"), Some(5)));
    assert!(field.banned());
}

fn typed_with_backspace(mut fake: Fake, keys: &str) -> String {
    let mut field = Field::new();
    for c in keys.chars() {
        if c == '<' {
            fake.text.pop();
            fake.old_answer = None;
            field.erased();
        } else {
            fake.key(&mut field, Key::Char(c));
        }
    }
    assert!(!field.banned(), "{keys}");
    fake.text
}

#[test]
fn word_given_back_as_keys_takes_its_mark_after_backspace() {
    for lags in [false, true] {
        for (keys, shown) in [
            ("vieet <j", "việt"),
            ("xin vieet <j nam", "xin việt nam"),
            ("vieet <<tj", "việt"),
            ("issue <s", "issues"),
        ] {
            let mut fake = Fake::new("");
            fake.lagging = lags;
            if lags && keys.contains("<<") {
                // Two Backspaces there leave the word unknown, as for any other word.
                continue;
            }
            assert_eq!(typed_with_backspace(fake, keys), shown, "{keys} lags {lags}");
        }
    }
}

#[test]
fn reopened_word_is_left_alone_after_the_caret_moved() {
    let (mut field, mut fake) = (Field::new(), Fake::new(""));
    fake.keys(&mut field, "vieet ");
    fake.text.pop();
    field.erased();
    field.moved();
    fake.keys(&mut field, "j");
    assert_eq!(fake.text, "vieetj");
}

/// Types `first` into an empty bar, then `offered` with a suggestion selected. The first of
/// `backspaces` takes the suggestion away, the others a letter each; `rest` follows.
fn past_a_suggestion(first: &str, offered: &str, backspaces: usize, rest: &str) -> String {
    let (mut field, mut fake) = bar();
    fake.keys(&mut field, first);
    fake.selected = 9;
    fake.keys(&mut field, offered);
    fake.selected = 0;
    for n in 0..backspaces {
        if n > 0 {
            fake.text.pop();
        }
        field.erased();
    }
    fake.keys(&mut field, rest);
    assert!(!field.banned());
    fake.text
}

#[test]
fn bar_backspace_on_a_suggestion_keeps_the_word() {
    assert_eq!(past_a_suggestion("t", "ie", 1, "engs "), "tiếng ");
    assert_eq!(past_a_suggestion("b", "an", 1, "j"), "bạn");
    assert_eq!(past_a_suggestion("t", "ieengs", 1, " "), "tiếng ");
    assert_eq!(past_a_suggestion("i", "ss", 1, "ue "), "issue ");
    assert_eq!(past_a_suggestion("a", "", 1, "s "), "á ");
}

#[test]
fn bar_backspaces_after_the_suggestion_shorten_the_word() {
    assert_eq!(past_a_suggestion("b", "am", 2, "nj "), "bạn ");
    assert_eq!(past_a_suggestion("b", "am", 3, "awngf "), "bằng ");
}

#[test]
fn backspace_on_a_selection_in_a_page_keeps_the_word_plain() {
    let (mut field, mut fake) = lagging("");
    fake.keys(&mut field, "t");
    fake.selected = 9;
    fake.keys(&mut field, "ie");
    fake.selected = 0;
    field.erased();
    fake.keys(&mut field, "engs");
    assert_eq!(fake.text, "tieengs");
}

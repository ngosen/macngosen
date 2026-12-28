//! Typing settings are one set for the whole process, so these tests have
//! a binary of their own and run one at a time.

use std::sync::{Mutex, MutexGuard, PoisonError};

use macngosen_field::console::{Console, Sent};
use macngosen_field::{Answer, Field, Key, Outcome, Reading, settings};

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn with(method: &str, modern_tone: bool) -> MutexGuard<'static, ()> {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    settings::apply(method, modern_tone);
    guard
}

/// A field that makes every edit at once and answers truthfully.
struct Box {
    field: Field,
    text: String,
    /// Answers as Chrome does: a browser whose text is a step behind.
    lagging: bool,
    address_bar: bool,
    password: bool,
    terminal: bool,
    shift: bool,
    /// Every edit is dropped, the text left as it was.
    drops_edits: bool,
}

impl Box {
    fn new() -> Self {
        Self { field: Field::new(), text: String::new(), lagging: false, address_bar: false, password: false, terminal: false, shift: false, drops_edits: false }
    }

    /// The first key after a pause.
    fn idle_key(&mut self, ch: char) {
        let before = self.text.clone();
        let reading = Reading {
            secure_input: Answer::No,
            password: Answer::No,
            document_access: Answer::Yes,
            selection: Some((before.encode_utf16().count() as u64, 0)),
            before: Some(&before),
            after: Some(None),
            distrusted: false,
            terminal: false,
            hidden_input: Answer::No,
            browser: self.lagging,
            lagging: self.lagging,
            idle: true,
            keeps_old_answer: false,
            address_bar: false,
            shift: false,
        };
        assert!(matches!(self.field.key(Key::Char(ch), &reading), Outcome::Pass));
        self.text.push(ch);
    }

    fn keys(&mut self, keys: &str) -> &str {
        for ch in keys.chars() {
            let units: Vec<u16> = self.text.encode_utf16().collect();
            let before = self.text.clone();
            let reading = Reading {
                secure_input: Answer::No,
                password: if self.password { Answer::Yes } else { Answer::No },
                document_access: Answer::Yes,
                selection: Some((units.len() as u64, 0)),
                before: Some(&before),
                after: Some(None),
                distrusted: false,
                terminal: self.terminal,
                hidden_input: Answer::No,
                browser: self.lagging,
                lagging: self.lagging,
                idle: false,
                keeps_old_answer: false,
                address_bar: self.address_bar,
                shift: self.shift,
            };
            match self.field.key(if ch == '\n' { Key::Enter } else { Key::Char(ch) }, &reading) {
                Outcome::Pass => self.text.push(ch),
                Outcome::Replace(_) if self.drops_edits => {
                    let caret = Some(units.len() as u64);
                    self.field.written(Some(&before), caret);
                    self.field.settle(self.field.edit_serial(), Some(&before), caret);
                }
                Outcome::Replace(edit) => {
                    self.text = String::from_utf16(&units[..units.len() - edit.delete_utf16]).unwrap();
                    self.text.push_str(&edit.insert);
                    let back = self.text.clone();
                    self.field.written(Some(&back), Some(back.encode_utf16().count() as u64));
                    if edit.pass_key {
                        self.text.push(ch);
                    }
                }
            }
        }
        &self.text
    }
}

impl Box {
    fn lock_tap(&mut self) {
        let units: Vec<u16> = self.text.encode_utf16().collect();
        let before = self.text.clone();
        let reading = Reading {
            secure_input: Answer::No,
            password: if self.password { Answer::Yes } else { Answer::No },
            document_access: Answer::Yes,
            selection: Some((units.len() as u64, 0)),
            before: Some(&before),
            after: Some(None),
            distrusted: false,
            terminal: self.terminal,
            hidden_input: Answer::No,
            browser: self.lagging,
            lagging: self.lagging,
            idle: false,
            keeps_old_answer: false,
            address_bar: self.address_bar,
            shift: false,
        };
        if let Outcome::Replace(edit) = self.field.lock_tap(&reading) {
            self.text = String::from_utf16(&units[..units.len() - edit.delete_utf16]).unwrap();
            self.text.push_str(&edit.insert);
            let back = self.text.clone();
            self.field.written(Some(&back), Some(back.encode_utf16().count() as u64));
        }
    }

    /// Backspace: the field may bring back what the last word end changed; else a character goes.
    fn backspace(&mut self) -> &str {
        let units: Vec<u16> = self.text.encode_utf16().collect();
        let before = self.text.clone();
        let reading = Reading {
            secure_input: Answer::No,
            password: if self.password { Answer::Yes } else { Answer::No },
            document_access: Answer::Yes,
            selection: Some((units.len() as u64, 0)),
            before: Some(&before),
            after: Some(None),
            distrusted: false,
            terminal: false,
            hidden_input: Answer::No,
            browser: self.lagging,
            lagging: self.lagging,
            idle: false,
            keeps_old_answer: false,
            address_bar: self.address_bar,
            shift: false,
        };
        match self.field.take_back(&reading) {
            Some(edit) => {
                self.text = String::from_utf16(&units[..units.len() - edit.delete_utf16]).unwrap();
                self.text.push_str(&edit.insert);
                let back = self.text.clone();
                self.field.written(Some(&back), Some(back.encode_utf16().count() as u64));
                if edit.pass_key {
                    // The key goes through after the edit.
                    self.text.pop();
                    self.field.erased();
                }
            }
            None => {
                self.text.pop();
                self.field.erased();
            }
        }
        &self.text
    }
}

fn typed(keys: &str) -> String {
    Box::new().keys(keys).to_owned()
}

#[test]
fn vni_types_marks_with_digits() {
    let _one = with("VNI", true);
    assert_eq!(typed("vie65t "), "việt ");
    assert_eq!(typed("d9i5 ho5c "), "đị học ");
    // Telex keys are letters here.
    assert_eq!(typed("vieejt "), "vieejt ");
}

#[test]
fn vni_leaves_a_number_alone() {
    let _one = with("VNI", true);
    assert_eq!(typed("2026 "), "2026 ");
    assert_eq!(typed("a 12 "), "a 12 ");
}

#[test]
fn telex_with_vni_takes_both() {
    let _one = with("Telex + VNI", true);
    assert_eq!(typed("vieejt vie65t "), "việt việt ");
}

#[test]
fn the_tone_goes_where_the_setting_says() {
    {
        let _one = with("Telex", true);
        assert_eq!(typed("hoaf "), "hoà ");
    }
    let _one = with("Telex", false);
    assert_eq!(typed("hoaf "), "hòa ");
}

#[test]
fn a_name_not_offered_types_telex() {
    let _one = with("VIQR", true);
    assert_eq!(settings::apply("VIQR", true), 0);
    assert_eq!(settings::apply("", true), 0);
    assert_eq!(settings::apply("vni", true), 1);
    assert_eq!(settings::apply("Telex + VNI", true), 2);
    settings::apply("nothing", true);
    assert_eq!(typed("vieejt "), "việt ");
}

#[test]
fn a_change_in_mid_word_leaves_the_word_and_takes_the_next() {
    let _one = with("Telex", true);
    let mut field = Box::new();
    assert_eq!(field.keys("vie"), "vie");
    settings::apply("VNI", true);
    // The word begun with the other rules is not followed any further.
    assert_eq!(field.keys("ej "), "vieej ");
    assert_eq!(field.keys("vie65t "), "vieej việt ");
}

#[test]
fn a_terminal_word_takes_the_change_too() {
    let _one = with("Telex", true);
    let mut console = Console::new();
    let mut line = String::new();
    let mut keys = |console: &mut Console, keys: &str| {
        for ch in keys.chars() {
            match console.key(ch, || Answer::No) {
                Sent::Pass => line.push(ch),
                Sent::Text(text) => {
                    for c in text.chars() {
                        if c == '\u{7f}' { line.pop(); } else { line.push(c); }
                    }
                }
            }
        }
        line.clone()
    };
    assert_eq!(keys(&mut console, "as "), "á ");
    settings::apply("VNI", true);
    assert_eq!(keys(&mut console, "a1 as "), "á á as ");
}

#[test]
fn vni_in_a_browser_page() {
    let _one = with("VNI", true);
    for (keys, text) in [
        ("xin cha2o ba5n", "xin chào bạn"),
        ("tie61ng d9a6y ngu7o7i2 d9u7o7ng2", "tiếng đây người đường"),
        ("na8m 2026 ", "năm 2026 "),
        ("issue ", "issue "),
    ] {
        let mut page = Box::new();
        page.lagging = true;
        assert_eq!(page.keys(keys), text);
    }
}

/// Stored values as the shell hands them over: a name, a tab and the value on each line.
fn stored(lines: &[(&str, &str)]) -> MutexGuard<'static, ()> {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let text: String = lines.iter().map(|(name, value)| format!("{name}\t{value}\n")).collect();
    settings::apply_stored(&text);
    guard
}

#[test]
fn nothing_stored_types_by_the_defaults_of_the_table() {
    let _one = stored(&[]);
    assert_eq!(typed("vieejt "), "việt ");
    assert_eq!(typed("hoaf "), "hoà ");
    assert_eq!(typed("nhw "), "như ");
    assert_eq!(typed("w "), "w ");
    assert_eq!(typed("ch]a "), "ch]a ");
    assert_eq!(typed("windows "), "windows ");
}

#[test]
fn w_types_u_horn_where_the_setting_says() {
    {
        let _one = stored(&[("W2U", "everywhere")]);
        assert_eq!(typed("w "), "ư ");
    }
    let _one = stored(&[("W2U", "disabled")]);
    assert_eq!(typed("nhw "), "nhw ");
    assert_eq!(typed("nhuw "), "như ");
}

#[test]
fn brackets_type_o_horn_and_u_horn_where_the_setting_says() {
    {
        let _one = stored(&[("BracketTransform", "everywhere")]);
        assert_eq!(typed("[ "), "ơ ");
    }
    let _one = stored(&[("BracketTransform", "non-start")]);
    assert_eq!(typed("ch]a "), "chưa ");
    assert_eq!(typed("[ "), "[ ");
}

#[test]
fn one_key_types_a_final_or_an_onset_when_switched_on() {
    {
        let _one = stored(&[]);
        assert_eq!(typed("zi "), "zi ");
    }
    {
        let _one = stored(&[("ShortFinals", "1")]);
        assert_eq!(typed("khoog "), "không ");
        assert_eq!(typed("zi "), "zi ");
    }
    let _one = stored(&[("ShortOnsets", "1")]);
    assert_eq!(typed("zi "), "đi ");
}

#[test]
fn a_word_that_is_not_vietnamese_keeps_its_marks_when_restoring_is_off() {
    let _one = stored(&[("AutoNonVnRestore", "0")]);
    assert_ne!(typed("windows "), "windows ");
    assert_eq!(typed("vieejt "), "việt ");
}

#[test]
fn a_stored_value_the_table_does_not_know_types_by_the_default() {
    let _one = stored(&[("W2U", "always"), ("ShortOnsets", "yes"), ("InputMethod", "VNI"), ("ModernStyle", "0")]);
    assert_eq!(typed("w "), "w ");
    assert_eq!(typed("zi "), "zi ");
    assert_eq!(typed("vie65t "), "việt ");
    assert_eq!(typed("hoa2 "), "hòa ");
}

#[test]
fn stored_values_count_as_a_change_only_when_they_differ() {
    let _one = stored(&[("W2U", "everywhere")]);
    let mut field = Box::new();
    assert_eq!(field.keys("vie"), "vie");
    // The same values again: the word being typed goes on.
    settings::apply_stored("W2U\teverywhere\n");
    assert_eq!(field.keys("ejt "), "việt ");
}

const QUICK: [(&str, &str); 2] = [("DoubleSpaceToPeriod", "1"), ("DoubleHyphenToEmDash", "1")];

#[test]
fn quick_two_spaces_end_a_sentence() {
    let _one = stored(&QUICK);
    assert_eq!(typed("xong  roi"), "xong. roi");
    assert_eq!(typed("a    "), "a. . ");
    assert_eq!(typed("vieejt  "), "việt. ");
    assert_eq!(typed("windows  "), "windows. ");
}

#[test]
fn quick_two_hyphens_make_a_long_dash() {
    let _one = stored(&QUICK);
    assert_eq!(typed("a--b"), "a\u{2014}b");
    assert_eq!(typed("a - -"), "a - -");
}

#[test]
fn quick_each_is_off_until_switched_on() {
    {
        let _one = stored(&[]);
        assert_eq!(typed("a  b--c"), "a  b--c");
    }
    let _one = stored(&[("DoubleSpaceToPeriod", "1")]);
    assert_eq!(typed("a  b--c"), "a. b--c");
}

#[test]
fn quick_pairs_typed_here_are_replaced_where_the_answers_lag() {
    let _one = stored(&QUICK);
    let mut browser = Box::new();
    browser.lagging = true;
    assert_eq!(browser.keys("a  b--c"), "a. b\u{2014}c");
    // The words around a pair keep their marks.
    let mut browser = Box::new();
    browser.lagging = true;
    assert_eq!(browser.keys("vieejt  rooif--nhes"), "việt. rồi\u{2014}nhé");
}

#[test]
fn quick_nothing_is_replaced_in_an_address_bar_or_a_terminal() {
    let _one = stored(&QUICK);
    let mut bar = Box::new();
    bar.lagging = true;
    bar.address_bar = true;
    assert_eq!(bar.keys("a  b--c"), "a  b--c");
    let mut terminal = Box::new();
    terminal.terminal = true;
    assert_eq!(terminal.keys("a  b--c"), "a  b--c");
}

#[test]
fn quick_a_space_typed_somewhere_else_is_no_pair() {
    let _one = stored(&QUICK);
    let mut field = Box::new();
    assert_eq!(field.keys("a "), "a ");
    // The caret was put after another space with the mouse.
    field.text = "xyz ".into();
    assert_eq!(field.keys(" "), "xyz  ");
}

#[test]
fn quick_a_password_field_is_left_as_typed() {
    let _one = stored(&QUICK);
    let mut field = Box::new();
    field.password = true;
    assert_eq!(field.keys("a  b--c"), "a  b--c");
}

#[test]
fn an_app_with_a_rule_types_by_it_and_the_next_app_by_the_general_settings() {
    let _one = stored(&[]);
    let rules = "com.example.vni\t\tVNI\t\tVni app\ncom.example.off\toff\t\t\tOff app\n";
    assert!(!settings::apply_for("", rules, "com.example.vni").1);
    assert_eq!(typed("vie65t "), "việt ");
    assert_eq!(typed("vieejt "), "vieejt ");
    assert!(settings::apply_for("", rules, "com.example.off").1);
    assert!(!settings::apply_for("", rules, "com.example.other").1);
    assert_eq!(typed("vieejt "), "việt ");
}

/// The table of abbreviations for one test; cleared when the guard goes.
struct Table {
    _one: MutexGuard<'static, ()>,
}

impl Drop for Table {
    fn drop(&mut self) {
        settings::apply_macros(false, true, "");
    }
}

fn with_macros(on: bool, capitalize: bool, table: &str) -> Table {
    let guard = with("Telex", false);
    settings::apply_macros(on, capitalize, table);
    Table { _one: guard }
}

#[test]
fn an_abbreviation_is_replaced_when_the_word_ends() {
    let _table = with_macros(true, true, "vn\tViệt Nam\nđc\tđịa chỉ\n");
    let mut field = Box::new();
    assert_eq!(field.keys("vn "), "Việt Nam ");
    assert_eq!(field.keys("o vn, "), "Việt Nam o Việt Nam, ");
    // The abbreviation is matched as shown: đc is typed ddc.
    let mut field = Box::new();
    assert_eq!(field.keys("ddc "), "địa chỉ ");
}

#[test]
fn an_abbreviation_takes_the_case_it_was_typed_in() {
    let _table = with_macros(true, true, "vn\tviệt nam\n");
    let mut field = Box::new();
    assert_eq!(field.keys("Vn VN vn "), "Việt nam VIỆT NAM việt nam ");
    drop(_table);
    let _table = with_macros(true, false, "vn\tviệt nam\n");
    let mut field = Box::new();
    assert_eq!(field.keys("VN "), "việt nam ");
}

#[test]
fn an_abbreviation_with_a_digit_or_a_symbol_is_replaced_at_the_space() {
    let _table = with_macros(true, true, "a1\tmột\n>=\t≥\nh2o\tnước\n");
    let mut field = Box::new();
    assert_eq!(field.keys("a1 "), "một ");
    assert_eq!(field.keys("x >= y "), "một x ≥ y ");
    let mut field = Box::new();
    assert_eq!(field.keys("h2o "), "nước ");
    // Symbols before the abbreviation stay as typed.
    let mut field = Box::new();
    assert_eq!(field.keys("(>= "), "(≥ ");
    // Inside a longer run it is not the abbreviation.
    let mut field = Box::new();
    assert_eq!(field.keys("ba1 xh2o "), "ba1 xh2o ");
}

/// Keys, and what abbreviations with a digit or a symbol leave of them at punctuation.
const AT_PUNCTUATION: [(&str, &str); 9] = [
    ("a1, a1. a1? ", "một, một. một? "),
    ("(a1) x", "(một) x"),
    ("vieejt a1, vieejt ", "việt một, việt "),
    // A longer one may still come, and does.
    ("h2o.vn ", "trang nước "),
    ("h2o. ", "h2o. "),
    ("h2o, ", "nước, "),
    // After a symbol the punctuation may go on with it.
    (">=, ", ">=, "),
    ("ba1, ", "ba1, "),
    ("a1.b ", "một.b "),
];

#[test]
fn an_abbreviation_with_a_digit_is_replaced_at_punctuation() {
    let _table = with_macros(true, true, "a1\tmột\n>=\t≥\nh2o\tnước\nh2o.vn\ttrang nước\n");
    for lagging in [false, true] {
        for (keys, want) in AT_PUNCTUATION {
            let mut field = Box::new();
            field.lagging = lagging;
            assert_eq!(field.keys(keys), want, "lagging {lagging}");
        }
    }
    let mut bar = Box::new();
    bar.lagging = true;
    bar.address_bar = true;
    assert_eq!(bar.keys("a1, "), "a1, ");
    let mut terminal = Box::new();
    terminal.terminal = true;
    assert_eq!(terminal.keys("a1, a1 "), "a1, một ");
    assert_eq!(in_terminal("a1, a1 ", Answer::No), "a1, một ");
}

#[test]
fn punctuation_after_an_abbreviation_still_ends_a_sentence_or_makes_a_pair() {
    let _table = with_macros(true, true, "a1\tmột\n");
    settings::apply_stored("InputMethod\tTelex\nAutoCapitalizeAfterPunctuation\t1\nDoubleHyphenToEmDash\t1\n");
    assert_eq!(typed("x a1. ddi a1-- "), "X một. Đi một— ");
}

#[test]
fn an_abbreviation_with_a_symbol_is_replaced_where_answers_lag_but_not_in_an_address_bar() {
    let _table = with_macros(true, true, "a1\tmột\n>=\t≥\n");
    let mut browser = Box::new();
    browser.lagging = true;
    assert_eq!(browser.keys("a1 x >= vieejt "), "một x ≥ việt ");
    let mut bar = Box::new();
    bar.lagging = true;
    bar.address_bar = true;
    assert_eq!(bar.keys("a1 >= "), "a1 >= ");
}

/// What a terminal's line shows for `keys`, typed through the console.
fn in_terminal(keys: &str, hides: Answer) -> String {
    let (mut console, mut line) = (macngosen_field::console::Console::new(), String::new());
    for c in keys.chars() {
        match console.terminal_key(c, || hides) {
            macngosen_field::console::Sent::Pass => line.push(c),
            macngosen_field::console::Sent::Text(text) => {
                for c in text.chars() {
                    if c == '\u{7f}' {
                        line.pop();
                    } else {
                        line.push(c);
                    }
                }
            }
        }
    }
    line
}

#[test]
fn in_a_terminal_abbreviations_are_replaced_but_never_where_input_is_hidden() {
    let _table = with_macros(true, true, "vn\tViệt Nam\na1\tmột\n>=\t≥\n");
    assert_eq!(in_terminal("echo vn a1 x >= y ", Answer::No), "echo Việt Nam một x ≥ y ");
    // Inside a longer run, and with a letter the typing changed, it is not the abbreviation.
    assert_eq!(in_terminal("ba1 ", Answer::No), "ba1 ");
    for hides in [Answer::Yes, Answer::Unknown] {
        assert_eq!(in_terminal("vn a1 >= ", hides), "vn a1 >= ");
    }
}

#[test]
fn in_a_terminal_read_in_place_an_abbreviation_with_a_symbol_is_replaced_at_a_space() {
    let _table = with_macros(true, true, "a1\tmột\n>=\t≥\n");
    let mut field = Box::new();
    field.terminal = true;
    assert_eq!(field.keys("echo a1 x >= y "), "echo một x ≥ y ");
}

#[test]
fn an_abbreviation_for_the_date_writes_the_date() {
    let _table = with_macros(true, true, "nay\t$DATE\n");
    let shown = typed("nay ");
    assert!(shown.starts_with(|c: char| c.is_ascii_digit()) && shown.contains("20"), "{shown}");
}

#[test]
fn in_a_terminal_only_a_space_replaces_an_abbreviation() {
    let _table = with_macros(true, true, "vn\tViệt Nam\n");
    assert_eq!(in_terminal("vn, vn. vn/ vn ", Answer::No), "vn, vn. vn/ Việt Nam ");
    let mut field = Box::new();
    field.terminal = true;
    assert_eq!(field.keys("vn, vn. vn/ vn "), "vn, vn. vn/ Việt Nam ");
    assert_eq!(typed("vn, "), "Việt Nam, ");
}

#[test]
fn in_a_terminal_read_in_place_enter_runs_the_line_shown() {
    let _table = with_macros(true, true, "vn\tViệt Nam\n");
    // The tone of `peks` moves at a word end elsewhere. An English word still comes back.
    for (keys, line) in [("echo vn", "echo vn"), ("echo peks", "echo peks"), ("echo tuyets", "echo tuyét"), ("less", "less")] {
        let mut field = Box::new();
        field.terminal = true;
        assert_eq!(field.keys(&format!("{keys}\n")), format!("{line}\n"));
    }
    assert_eq!(typed("vn\n"), "Việt Nam\n");
}

/// Keys, and what a word that starts with `/` leaves of them.
const SLASHES: [(&str, &str); 9] = [
    ("x /help vieejt ", "x /help việt "),
    ("x /cost ", "x /cost "),
    ("x ./tieesng ", "x ./tieesng "),
    ("x ~/aas/ddi ", "x ~/aas/ddi "),
    ("x (/less) ", "x (/less) "),
    ("km/h vaf/hoawcj ", "km/h và/hoặc "),
    ("ddi/vieejt ", "đi/việt "),
    ("x /aas--b  c ", "x /aas--b. c "),
    ("x /a1 a1 ", "x /a1 một "),
];

#[test]
fn a_word_that_starts_with_a_slash_is_typed_as_it_is() {
    let _table = with_macros(true, true, "a1\tmột\n");
    settings::apply_stored("InputMethod\tTelex\nDoubleSpaceToPeriod\t1\nDoubleHyphenToEmDash\t1\nCapitalizeLineStart\t0\n");
    for lagging in [false, true] {
        for (keys, want) in SLASHES {
            let mut field = Box::new();
            field.lagging = lagging;
            assert_eq!(field.keys(keys), want, "lagging {lagging}");
        }
    }
    for (keys, want) in SLASHES.into_iter().filter(|(keys, _)| !keys.contains("  ")) {
        assert_eq!(in_terminal(keys, Answer::No), want);
    }
    // At the start of a field, and after a click into the word.
    assert_eq!(typed("/aas"), "/aas");
    let mut field = Box::new();
    field.text = "xem /aa".into();
    field.field.moved();
    assert_eq!(field.keys("sf "), "xem /aasf ");
    // A path longer than what is read before the caret.
    let long = format!("/{}", "abc/".repeat(40));
    assert_eq!(typed(&format!("x {long}aas ")), format!("x {long}aas "));
}

#[test]
fn a_slash_at_the_start_of_a_terminal_line_is_known_after_enter_only() {
    let _one = with("Telex", true);
    let mut console = Console::new();
    let keys = |console: &mut Console, keys: &str| -> Vec<Sent> { keys.chars().map(|c| console.terminal_key(c, || Answer::No)).collect() };
    console.new_line();
    assert!(keys(&mut console, "/aas ").iter().all(|s| *s == Sent::Pass));
    console.new_line();
    assert!(keys(&mut console, "aa").contains(&Sent::Text("\u{7f}â".into())));
    // An arrow key: a slash may be anywhere.
    console.forget();
    assert!(keys(&mut console, "/aa").contains(&Sent::Text("\u{7f}â".into())));
}

#[test]
fn enter_brings_an_english_word_back_in_a_terminal_followed_by_its_keys() {
    let _table = with_macros(true, true, "vn\tViệt Nam\n");
    for (keys, sent) in [("less", Some("s")), ("vn", None), ("peks", None), ("tieesng", None), ("x /less", None), ("less ", None)] {
        let mut console = Console::new();
        keys.chars().for_each(|c| drop(console.terminal_key(c, || Answer::No)));
        let mut hidden = Console::new();
        keys.chars().for_each(|c| drop(hidden.terminal_key(c, || Answer::No)));
        assert_eq!(hidden.end_line(|| Answer::Yes), None);
        assert_eq!(console.end_line(|| Answer::No).as_deref(), sent, "{keys}");
        assert_eq!(console.end_line(|| Answer::No), None, "the line is gone");
    }
}

#[test]
fn the_slash_rule_can_be_off_in_the_stored_settings() {
    let one = with_stored("InputMethod\tTelex\nRawWordAfterSlash\t0\n");
    let shown = typed("x /vieejt ");
    settings::apply_stored("InputMethod\tTelex\n");
    drop(one);
    assert_eq!(shown, "x /việt ");
}

/// Sentences whose words are spelt by the words before them.
const SENTENCES: [&str; 5] = ["I think this ", "the test has ", "toi di hoc roi ", "it is easy to use ", "ban cos bieets khoong "];

#[test]
fn a_word_remembered_from_its_keys_knows_the_sentence_as_one_read_in_place() {
    let _one = with("Telex", true);
    for keys in SENTENCES {
        let read = typed(keys);
        assert_eq!(in_terminal(keys, Answer::No), read);
        assert_eq!(console_typed(keys, false), read);
        assert_eq!(composed(&mut Console::new(), keys), read);
    }
    assert_eq!(typed("I think this "), "I think this ");
}

#[test]
fn after_a_word_typed_into_hidden_input_nothing_is_remembered() {
    let _one = with("Telex", true);
    let line = |second: Answer| {
        let mut console = Console::new();
        let mut line = String::new();
        for (i, ch) in "I think this ".chars().enumerate() {
            // What is typed in the second word is hidden; the third word is asked anew.
            match console.terminal_key(ch, || if (2..8).contains(&i) { second } else { Answer::No }) {
                Sent::Pass => line.push(ch),
                Sent::Text(text) => {
                    for c in text.chars() {
                        if c == '\u{7f}' { line.pop(); } else { line.push(c) }
                    }
                }
            }
        }
        line
    };
    assert_eq!(line(Answer::No), "I think this ");
    for hides in [Answer::Yes, Answer::Unknown] {
        assert_eq!(line(hides), "I think thí ", "the word stands alone again");
    }
}

#[test]
fn an_abbreviation_with_a_symbol_stays_when_abbreviations_are_off() {
    let _table = with_macros(false, true, ">=\t≥\n");
    let mut field = Box::new();
    assert_eq!(field.keys(">= "), ">= ");
}

#[test]
fn abbreviations_switched_off_or_removed_stay_as_typed() {
    let table = with_macros(false, true, "vn\tViệt Nam\n");
    let mut field = Box::new();
    assert_eq!(field.keys("vn "), "vn ");
    drop(table);
    let _table = with_macros(true, true, "");
    let mut field = Box::new();
    assert_eq!(field.keys("vn "), "vn ");
}

#[test]
fn a_password_field_takes_no_abbreviation() {
    let _table = with_macros(true, true, "vn\tViệt Nam\n");
    let mut field = Box::new();
    field.password = true;
    assert_eq!(field.keys("vn "), "vn ");
}

/// Chat abbreviations for one test; switched off when the guard goes.
struct Chat {
    _one: MutexGuard<'static, ()>,
}

impl Drop for Chat {
    fn drop(&mut self) {
        settings::apply_chat(false, None);
    }
}

fn with_chat(on: bool) -> Chat {
    let guard = with("Telex", false);
    settings::apply_chat(on, None);
    Chat { _one: guard }
}

#[test]
fn a_chat_abbreviation_is_written_out_at_a_space() {
    let _chat = with_chat(true);
    assert_eq!(typed("ko dc "), "không được ");
    // Ordinary words go on as before.
    assert_eq!(typed("vieejt ko "), "việt không ");
}

#[test]
fn backspace_right_after_brings_the_abbreviation_back() {
    let _chat = with_chat(true);
    let mut field = Box::new();
    assert_eq!(field.keys("a ko "), "a không ");
    assert_eq!(field.backspace(), "a ko");
    // Only right after: later Backspace erases a character.
    let mut field = Box::new();
    assert_eq!(field.keys("ko a"), "không a");
    assert_eq!(field.backspace(), "không ");
    assert_eq!(field.backspace(), "không");
}

#[test]
fn chat_abbreviations_stay_where_backspace_cannot_bring_them_back() {
    let _chat = with_chat(true);
    let mut field = Box::new();
    field.password = true;
    assert_eq!(field.keys("ko "), "ko ");
    let mut field = Box::new();
    field.lagging = true;
    field.address_bar = true;
    assert_eq!(field.keys("ko "), "ko ");
    let mut field = Box::new();
    field.terminal = true;
    assert_eq!(field.keys("ko "), "ko ");
}

#[test]
fn where_answers_lag_a_chat_abbreviation_typed_here_is_written_out_and_taken_back() {
    let _chat = with_chat(true);
    let mut field = Box::new();
    field.lagging = true;
    assert_eq!(field.keys("a ko dc vieejt "), "a không được việt ");
    let mut field = Box::new();
    field.lagging = true;
    assert_eq!(field.keys("a ko "), "a không ");
    assert_eq!(field.backspace(), "a ko");
    // The next word is typed as usual.
    assert_eq!(field.keys(" vieejt "), "a ko việt ");
}

/// Keys, what a plain space makes of them, and what is there after a Backspace.
const SPACE_FIXES: [(&str, &str, &str); 3] =
    [("ok dduowjcd", "ok được ", "ok đượcd"), ("ok coongty", "ok công ty ", "ok côngty"), ("ok choor", "ok chỗ ", "ok chổ")];

#[test]
fn a_space_drops_extra_keys_splits_a_word_and_puts_hoi_and_nga_right() {
    let _one = with("Telex", false);
    for lagging in [false, true] {
        for (keys, want, back) in SPACE_FIXES {
            let mut field = Box::new();
            field.lagging = lagging;
            assert_eq!(field.keys(&format!("{keys} ")), want, "lagging {lagging}");
            assert_eq!(field.backspace(), back, "lagging {lagging}");
            // Brought back, it stays.
            assert_eq!(field.keys(" "), format!("{back} "), "lagging {lagging}");
        }
    }
    assert_eq!(typed("choor, "), "chổ, ");
}

#[test]
fn a_space_fixes_nothing_where_it_cannot_be_taken_back_or_comes_with_shift() {
    let _one = with("Telex", false);
    for (keys, _, as_shown) in SPACE_FIXES {
        for place in 0..3 {
            let mut field = Box::new();
            match place {
                0 => field.terminal = true,
                1 => (field.lagging, field.address_bar) = (true, true),
                _ => field.shift = true,
            }
            assert_eq!(field.keys(&format!("{keys} ")), format!("{as_shown} "), "place {place}");
        }
        assert_eq!(in_terminal(&format!("{keys} "), Answer::No), format!("{as_shown} "));
    }
}

#[test]
fn putting_hoi_and_nga_right_can_be_switched_off() {
    let one = with_stored("InputMethod\tTelex\nFixMisspellings\t0\n");
    let shown = typed("choor dduowjcd ");
    settings::apply_stored("InputMethod\tTelex\n");
    drop(one);
    assert_eq!(shown, "chổ được ");
}

#[test]
fn a_composed_word_is_fixed_by_a_plain_space_only() {
    let _one = with("Telex", false);
    for (keys, want, back) in SPACE_FIXES {
        let (word, want, back) = (&keys[3..], &want[3..], &back[3..]);
        let mut console = Console::new();
        assert_eq!(composed(&mut console, &format!("{word} ")), want);
        assert_eq!(console.take_back(want).map(|(_, text)| text.ends_with(' ')), Some(true), "{back}");
        // Enter and arrow keys end the word as a space would, but fix nothing.
        let mut console = Console::new();
        assert_eq!(composed(&mut console, word), back);
        assert_eq!(console.composed_key(' ', false), Sent::Pass);
    }
}

#[test]
fn chat_abbreviations_switched_off_stay_as_typed() {
    let _chat = with_chat(false);
    assert_eq!(typed("ko dc "), "ko dc ");
}

#[test]
fn switching_chat_abbreviations_off_ends_them_also_after_a_take_back() {
    let file = std::env::temp_dir().join(format!("macngosen-chat-{}.tsv", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let guard = with("Telex", false);
    settings::apply_chat(true, Some(&file));
    let chat = Chat { _one: guard };
    let mut field = Box::new();
    assert_eq!(field.keys("ko "), "không ");
    assert_eq!(field.backspace(), "ko");
    let mut field = Box::new();
    assert_eq!(field.keys("dc a"), "được a");
    assert_eq!(field.backspace(), "được ");
    settings::apply_chat(false, Some(&file));
    assert_eq!(typed("ko "), "ko ");
    assert_eq!(typed("a ko dc "), "a ko dc ");
    drop(chat);
    let _ = std::fs::remove_file(&file);
}

fn with_stored(stored: &str) -> MutexGuard<'static, ()> {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    settings::apply_stored(stored);
    guard
}

const CAPITALS: &str = "InputMethod\tTelex\nAutoCapitalizeAfterPunctuation\t1\n";

#[test]
fn a_sentence_starts_with_a_capital() {
    let _one = with_stored(CAPITALS);
    assert_eq!(typed("xin chao. ban oi? co! a"), "Xin chao. Ban oi? Co! A");
    // The capital is the word's first letter for the engine too.
    assert_eq!(typed("a. vieejt "), "A. Việt ");
    // Not after a mark inside a word or a number.
    assert_eq!(typed("a.b 1.5 c"), "A.b 1.5 c");
}

#[test]
fn a_line_starts_with_a_capital() {
    let _one = with_stored(CAPITALS);
    let mut field = Box::new();
    field.text = "dong mot\n".into();
    assert_eq!(field.keys("hai ba"), "dong mot\nHai ba");
    // In the middle of a line nothing changes.
    let mut field = Box::new();
    field.text = "dong mot ".into();
    assert_eq!(field.keys("hai"), "dong mot hai");
}

#[test]
fn a_sentence_and_a_line_have_a_switch_each() {
    let keys = "xong. roi\nhai";
    for (sentence, line, want) in [("1", "0", "xong. Roi\nhai"), ("0", "1", "Xong. roi\nHai"), ("1", "1", "Xong. Roi\nHai")] {
        let _one = with_stored(&format!("AutoCapitalizeAfterPunctuation\t{sentence}\nCapitalizeLineStart\t{line}\n"));
        assert_eq!(typed(keys), want);
        // Where answers lag, Enter tells of a new line; nothing tells of an empty field.
        let mut field = Box::new();
        field.lagging = true;
        assert_eq!(field.keys(keys), want.replacen("Xong", "xong", 1));
    }
}

#[test]
fn an_english_word_is_kept_first_when_asked() {
    for (on, want) in [("0", "í "), ("1", "is ")] {
        let _one = with_stored(&format!("InputMethod\tTelex\nPreferEnglish\t{on}\n"));
        assert_eq!(typed("is "), want);
    }
    // VNI types its marks with digits: nothing to prefer.
    let _one = with_stored("InputMethod\tVNI\nPreferEnglish\t1\n");
    assert_eq!(typed("i1 "), "í ");
}

#[test]
fn two_spaces_end_a_sentence_for_the_capital_too() {
    let _one = with_stored("InputMethod\tTelex\nAutoCapitalizeAfterPunctuation\t1\nDoubleSpaceToPeriod\t1\n");
    assert_eq!(typed("xong  roi"), "Xong. Roi");
}

#[test]
fn no_capital_where_it_is_off_or_cannot_be_written() {
    {
        let _one = with("Telex", false);
        assert_eq!(typed("a. b"), "a. b");
    }
    let _one = with_stored(CAPITALS);
    let mut field = Box::new();
    field.password = true;
    assert_eq!(field.keys("a. b"), "a. b");
    let mut field = Box::new();
    field.lagging = true;
    field.password = true;
    assert_eq!(field.keys("a. b"), "a. b");
    let mut field = Box::new();
    field.terminal = true;
    assert_eq!(field.keys("a. b"), "a. b");
    // An address is searched for as typed.
    let mut field = Box::new();
    field.lagging = true;
    field.address_bar = true;
    assert_eq!(field.keys("a. b"), "a. b");
}

#[test]
fn where_answers_lag_a_sentence_typed_here_starts_with_a_capital() {
    let _one = with_stored(CAPITALS);
    let mut field = Box::new();
    field.lagging = true;
    // Only what the keys tell: the start of the field is not known there.
    assert_eq!(field.keys("a. b"), "a. B");
    // The word the capital starts still gets its marks.
    let mut field = Box::new();
    field.lagging = true;
    assert_eq!(field.keys("1 xin chaof. banj owi? ddi"), "1 xin chào. Bạn ơi? Đi");
}

#[test]
fn the_first_key_after_a_changed_setting_is_a_capital_too() {
    let _one = with("Telex", false);
    // A field that was there before the setting changed.
    let mut field = Box::new();
    settings::apply_stored(CAPITALS);
    assert_eq!(field.keys("xin chao. ban"), "Xin chao. Ban");
}

/// The user's own words for one test; none when the guard goes.
struct Mine {
    _one: MutexGuard<'static, ()>,
}

impl Drop for Mine {
    fn drop(&mut self) {
        settings::apply_words(false, "");
    }
}

fn with_words(on: bool, words: &str) -> Mine {
    let guard = with("Telex", true);
    settings::apply_words(on, words);
    Mine { _one: guard }
}

#[test]
fn a_word_of_the_users_own_is_not_given_back_as_keys() {
    {
        let _one = with("Telex", true);
        assert_eq!(typed("pawsl busc "), "pawsl busc ");
    }
    let _mine = with_words(true, "pắl\nbúc\n");
    assert_eq!(typed("pawsl busc "), "pắl búc ");
    // Any other word is still given back.
    assert_eq!(typed("bluws "), "bluws ");
}

#[test]
fn the_users_words_do_nothing_while_switched_off() {
    let _mine = with_words(false, "pắl\n");
    assert_eq!(typed("pawsl "), "pawsl ");
}

/// The word store on the small test table of Tim Sen, opened once for the tests here.
fn with_store(options: wingosen_typing::GuessOptions) -> Guessing {
    let guard = with("Telex", true);
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let learned = std::env::temp_dir().join(format!("macngosen-learned-{}", std::process::id()));
    settings::open_store(data.join("tiny.timsen"), data.join("tiny.names"), learned);
    for _ in 0..400 {
        if wingosen_typing::store().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(wingosen_typing::store().is_some(), "the store did not open");
    settings::apply_guess(options, false, 2);
    Guessing { _one: guard }
}

struct Guessing {
    _one: MutexGuard<'static, ()>,
}

impl Drop for Guessing {
    fn drop(&mut self) {
        settings::apply_guess(wingosen_typing::guess_options(None, None), false, 2);
    }
}

const FIX: (Option<u32>, Option<u32>) = (None, Some(1));
const MARKS: (Option<u32>, Option<u32>) = (Some(1), None);

fn guessing(switches: (Option<u32>, Option<u32>)) -> Guessing {
    with_store(wingosen_typing::guess_options(switches.0, switches.1))
}

#[test]
fn a_mistyped_word_is_fixed_only_with_the_switch_on() {
    {
        let _g = guessing((None, None));
        assert_eq!(typed("otoi "), "otoi ");
    }
    let _g = guessing(FIX);
    assert_eq!(typed("otoi "), "tôi ");
    // Fixing alone adds no marks to words typed without them.
    assert_eq!(typed("khong co "), "khong co ");
}

#[test]
fn marks_are_guessed_only_with_the_switch_on() {
    let _g = guessing(MARKS);
    assert_eq!(typed("khong co gi "), "khong có gi ");
}

#[test]
fn backspace_right_after_takes_a_guess_back() {
    let _g = guessing(MARKS);
    let mut field = Box::new();
    assert_eq!(field.keys("khong co "), "khong có ");
    assert_eq!(field.backspace(), "khong co");
    // Taken back, it is not guessed again.
    assert_eq!(field.keys(" "), "khong co ");
}

#[test]
fn where_answers_lag_words_typed_here_are_fixed_guessed_and_taken_back() {
    let _g = guessing((Some(1), Some(1)));
    let mut field = Box::new();
    field.lagging = true;
    assert_eq!(field.keys("khong co otoi "), "khong có tôi ");
    let mut field = Box::new();
    field.lagging = true;
    assert_eq!(field.keys("khong co "), "khong có ");
    assert_eq!(field.backspace(), "khong co");
}

#[test]
fn nothing_is_guessed_in_an_address_bar_or_a_terminal() {
    let typed_in = |bar: bool, keys: &str| {
        let mut field = Box::new();
        field.lagging = bar;
        field.address_bar = bar;
        field.terminal = !bar;
        field.keys(keys).to_owned()
    };
    let plain = {
        let _g = guessing((None, None));
        (typed_in(true, "khong co gi otoi "), typed_in(false, "khong co gi otoi "))
    };
    let _g = guessing((Some(1), Some(1)));
    assert_eq!((typed_in(true, "khong co gi otoi "), typed_in(false, "khong co gi otoi ")), plain);
}

#[test]
fn what_was_typed_is_learned_listed_and_forgotten() {
    let _g = guessing(FIX);
    settings::apply_guess(wingosen_typing::guess_options(None, Some(1)), true, 2);
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let (table, names) = (data.join("tiny.timsen"), data.join("tiny.names"));
    let learned = std::env::temp_dir().join(format!("macngosen-learned-{}", std::process::id()));
    let _ = std::fs::remove_file(&learned);
    let mut field = Box::new();
    for _ in 0..4 {
        field.keys("tooi gawjp quyeenf bajn. ");
    }
    // Leaving the field ends the sentence, which is what the store learns from.
    field.field.moved();
    assert_eq!(wingosen_typing::save_and_wait(), Ok(true));
    assert!(std::fs::metadata(&learned).is_ok_and(|m| m.len() > 0));
    let view = |wanted: &str| macngosen_settings::learned_view(&table, &names, &learned, wanted);
    // Only the words the table lacks.
    assert_eq!(view(""), r#"{"line":"Đã học 2 chữ mới.","count":2,"words":["gặp","quyền"]}"#);
    assert_eq!(view("QUYỀN"), r#"{"line":"Đã học 2 chữ mới.","count":2,"words":["quyền"]}"#);
    assert_eq!(macngosen_settings::learned_forget(&table, &names, &learned, "quyền"), "Đã quên “quyền”.");
    assert_eq!(view(""), r#"{"line":"Đã học 1 chữ mới.","count":1,"words":["gặp"]}"#);
    assert_eq!(macngosen_settings::learned_forget_all(&learned), "Đã quên hết những gì Đoán dấu đã học.");
    assert_eq!(view(""), r#"{"line":"Chưa học chữ mới nào.","count":0,"words":[]}"#);
    // A table that cannot be read is said, not shown as nothing learned.
    assert!(macngosen_settings::learned_view(&data.join("none"), &names, &learned, "").contains("Chưa đọc được"));
}

use wingosen_typing::TapKey;

/// As the shell does: a tap is taken with what the field answers then.
fn tap(field: &mut Box, key: TapKey) {
    field.field.modifier(key, true, 1000);
    if field.field.modifier(key, false, 1050) {
        field.lock_tap();
    }
}

#[test]
fn further_taps_swap_the_word_with_its_keys() {
    let _one = with_stored("InputMethod\tTelex\nAutoNonVnRestore\t1\n");
    for terminal in [false, true] {
        let mut field = Box::new();
        field.terminal = terminal;
        // The last letter reached the field only.
        for (keys, marks) in [("vieejt", "việt"), ("tieesng", "tiếng")] {
            field.text = "ok ".into();
            field.field.moved();
            field.keys(keys);
            for want in [marks, keys, marks, keys] {
                tap(&mut field, TapKey::Ctrl);
                assert_eq!(field.text, format!("ok {want}"));
            }
            // The next keys start a new word, and the space leaves it.
            assert_eq!(field.keys("s a "), format!("ok {keys}s a "));
        }
    }
}

#[test]
fn a_further_tap_elsewhere_only_keeps_the_word() {
    let _one = with("Telex", false);
    // The same word at another place.
    let line = "a".repeat(40);
    let mut field = Box::new();
    field.keys(&format!("{line} tieesng"));
    tap(&mut field, TapKey::Ctrl);
    let other = format!("{line}{line} tiếng");
    field.text.clone_from(&other);
    tap(&mut field, TapKey::Ctrl);
    assert_eq!(field.text, other);
    // A click in between.
    let mut field = Box::new();
    field.keys("tieesng");
    tap(&mut field, TapKey::Ctrl);
    field.field.moved();
    tap(&mut field, TapKey::Ctrl);
    assert_eq!(field.text, "tiếng");
    // After a word, in a password field, and where answers lag.
    let mut field = Box::new();
    field.keys("tieesng ");
    (0..2).for_each(|_| tap(&mut field, TapKey::Ctrl));
    assert_eq!(field.text, "tiếng ");
    for place in 0..2 {
        let mut field = Box::new();
        field.lagging = place == 0;
        field.keys("tieesng");
        field.password = place == 1;
        (0..3).for_each(|_| tap(&mut field, TapKey::Ctrl));
        assert_eq!(field.text, "tiếng");
    }
}

/// Keys that only follow the word, a tap (`~`), and a key that would change the word.
const TAPPED: [(&str, &str); 4] = [("a~s ", "as "), ("vie~es ", "vieé "), ("to~o ", "too "), ("x to~o tieesng ", "x too tiếng ")];

#[test]
fn a_tap_keeps_the_whole_word_where_answers_lag_and_in_terminals() {
    let _one = with("Telex", false);
    for (typed, want) in TAPPED {
        let (before, after) = typed.split_once('~').unwrap();
        for place in 0..3 {
            let mut field = Box::new();
            field.lagging = place == 0;
            field.terminal = place == 1;
            if place == 2 {
                let (mut console, mut line) = (Console::new(), String::new());
                let mut type_in = |console: &mut Console, keys: &str| {
                    for c in keys.chars() {
                        match console.terminal_key(c, || Answer::No) {
                            Sent::Pass => line.push(c),
                            Sent::Text(text) => {
                                for c in text.chars() {
                                    if c == '\u{7f}' { line.pop().map_or((), drop) } else { line.push(c) }
                                }
                            }
                        }
                    }
                };
                type_in(&mut console, before);
                console.lock();
                type_in(&mut console, after);
                assert_eq!(line, want, "console");
                continue;
            }
            field.keys(before);
            tap(&mut field, TapKey::Ctrl);
            assert_eq!(field.keys(after), want, "place {place}");
        }
    }
}

#[test]
fn a_composed_word_after_a_slash_is_typed_as_it_is() {
    let _one = with("Telex", false);
    let mut console = Console::new();
    for (passed, word, want) in [("\n/", "aas", "aas"), (" ", "aas", "ấ"), (" ~/", "ddi", "ddi"), (" a/", "ddi", "đi")] {
        passed.chars().for_each(|c| console.passed(c));
        let mut shown = String::new();
        for c in word.chars() {
            match console.composed_key(c, false) {
                Sent::Pass => shown.push(c),
                Sent::Text(text) => {
                    for c in text.chars() {
                        if c == '\u{7f}' { shown.pop().map_or((), drop) } else { shown.push(c) }
                    }
                }
            }
        }
        assert_eq!(shown, want, "{passed:?}");
        console.composed_key(' ', true);
    }
}

#[test]
fn a_tap_keeps_a_word_remembered_from_its_keys() {
    let _one = with("Telex", false);
    let mut console = Console::new();
    let mut keys = |keys: &str| keys.chars().map(|c| console.terminal_key(c, || Answer::No)).collect::<Vec<_>>();
    assert_eq!(keys("vieet").last(), Some(&Sent::Pass));
    console.lock();
    assert_eq!(console.terminal_key('s', || Answer::No), Sent::Pass);
    assert_eq!(console.terminal_key(' ', || Answer::No), Sent::Pass);
}

#[test]
fn a_tap_of_ctrl_keeps_the_word_as_it_is_shown() {
    let _one = with("Telex", false);
    assert_eq!(typed("vieets "), "viết ");
    let mut field = Box::new();
    assert_eq!(field.keys("vieet"), "viêt");
    tap(&mut field, TapKey::Ctrl);
    assert_eq!(field.keys("s "), "viêts ");
    // The next word is typed as ever.
    assert_eq!(field.keys("vieets "), "viêts viết ");
}

#[test]
fn the_lock_key_is_the_one_the_setting_names() {
    {
        let _one = with_stored("InputMethod\tTelex\nLockWordKey\toff\n");
        let mut field = Box::new();
        field.keys("vieet");
        tap(&mut field, TapKey::Ctrl);
        assert_eq!(field.keys("s "), "viết ");
    }
    let _one = with_stored("InputMethod\tTelex\nLockWordKey\tshift\n");
    let mut field = Box::new();
    field.keys("vieet");
    tap(&mut field, TapKey::Ctrl);
    assert_eq!(field.keys("s "), "viết ");
    field.keys("vieet");
    tap(&mut field, TapKey::Shift);
    assert_eq!(field.keys("s "), "viết viêts ");
}

#[test]
fn a_modifier_held_with_a_key_or_for_long_is_no_tap() {
    let _one = with("Telex", false);
    let mut field = Box::new();
    field.keys("vieet");
    // Held too long.
    field.field.modifier(TapKey::Ctrl, true, 1000);
    field.field.modifier(TapKey::Ctrl, false, 3000);
    assert_eq!(field.keys("s "), "viết ");
    // Shift held to type a capital.
    field.keys("vieet");
    field.field.modifier(TapKey::Shift, true, 5000);
    field.field.modifier(TapKey::Other, true, 5010);
    field.field.modifier(TapKey::Shift, false, 5020);
    assert_eq!(field.keys("s "), "viết viết ");
}

#[test]
fn the_lock_holds_where_answers_lag_too() {
    let _one = with("Telex", false);
    let mut field = Box::new();
    field.lagging = true;
    assert_eq!(field.keys("vieet"), "viêt");
    tap(&mut field, TapKey::Ctrl);
    assert_eq!(field.keys("s "), "viêts ");
}

const TCVN3: &str = "InputMethod\tTelex\nOutputCharset\tTCVN3 (ABC)\n";

#[test]
fn an_old_charset_is_typed_where_the_setting_asks() {
    {
        let _one = with_stored(TCVN3);
        assert_eq!(typed("vieejt nam dduowngf "), "viÖt nam ®\u{ad}êng ");
    }
    {
        let _one = with_stored("InputMethod\tTelex\nOutputCharset\tVNI Windows\n");
        assert_eq!(typed("vieejt nam dduowngf "), "vieät nam ñöôøng ");
    }
    // A name the table does not know types Unicode.
    let _one = with_stored("InputMethod\tTelex\nOutputCharset\tVISCII\n");
    assert_eq!(typed("vieejt "), "việt ");
}

#[test]
fn a_terminal_is_typed_in_unicode_whatever_the_charset() {
    let _one = with_stored(TCVN3);
    let mut field = Box::new();
    field.terminal = true;
    assert_eq!(field.keys("vieejt "), "việt ");
    // And an ordinary field right after is in the charset again.
    assert_eq!(typed("vieejt "), "viÖt ");
}

fn console_typed(keys: &str, terminal: bool) -> String {
    use macngosen_field::console::{Console, Sent};
    let mut console = Console::new();
    let mut shown = String::new();
    for ch in keys.chars() {
        let sent = if terminal { console.terminal_key(ch, || Answer::No) } else { console.key(ch, || Answer::No) };
        match sent {
            Sent::Pass => shown.push(ch),
            Sent::Text(text) => {
                for c in text.chars() {
                    if c == '\u{7f}' || c == '\u{8}' {
                        shown.pop();
                    } else {
                        shown.push(c);
                    }
                }
            }
        }
    }
    shown
}

#[test]
fn a_word_remembered_for_a_terminal_is_unicode_whatever_the_charset() {
    let _one = with_stored(TCVN3);
    assert_eq!(console_typed("vieejt ", true), "việt ");
    // A word composed as marked text elsewhere is in the charset.
    assert_eq!(console_typed("vieejt ", false), "viÖt ");
    assert_eq!(typed("vieejt "), "viÖt ");
}

/// What a word composed as marked text shows after these keys.
fn composed(console: &mut Console, keys: &str) -> String {
    let mut shown = String::new();
    for ch in keys.chars() {
        match console.composed_key(ch, ch == ' ') {
            Sent::Pass => shown.push(ch),
            Sent::Text(text) => {
                for c in text.chars() {
                    if c == '\u{7f}' {
                        shown.pop();
                    } else {
                        shown.push(c);
                    }
                }
            }
        }
    }
    shown
}

#[test]
fn a_composed_word_writes_a_chat_abbreviation_out_and_backspace_brings_it_back() {
    let _chat = with_chat(true);
    let mut console = Console::new();
    assert_eq!(composed(&mut console, "ko "), "không ");
    assert!(console.can_take_back());
    // The Backspace goes through after the edit and erases the space written back for it.
    // The edit is the smallest one: what matters is the text it leaves.
    let before: Vec<u16> = "a không ".encode_utf16().collect();
    let (delete, insert) = console.take_back("a không ").unwrap();
    assert_eq!(String::from_utf16(&before[..before.len() - delete]).unwrap() + &insert, "a ko ");
    assert!(!console.can_take_back());
    // Text that is not what the word end left brings nothing back.
    let mut console = Console::new();
    assert_eq!(composed(&mut console, "ko "), "không ");
    assert_eq!(console.take_back("khác "), None);
}

#[test]
fn a_terminal_keeps_a_chat_abbreviation_also_after_a_composed_word() {
    let _chat = with_chat(true);
    let mut console = Console::new();
    assert_eq!(composed(&mut console, "ko "), "không ");
    console.forget();
    let mut line = String::new();
    for ch in "ko ".chars() {
        match console.terminal_key(ch, || Answer::No) {
            Sent::Pass => line.push(ch),
            Sent::Text(text) => line.push_str(&text),
        }
    }
    assert_eq!(line, "ko ");
}

#[test]
fn a_composed_word_starts_a_sentence_with_a_capital() {
    let _one = with_stored(CAPITALS);
    let mut field = Box::new();
    field.lagging = true;
    // The first word of a field is not known to start a sentence where answers lag.
    assert_eq!(field.field.composed_letter('a'), None);
    field.keys(". ");
    assert_eq!(field.field.composed_letter('b'), Some('B'));
    assert_eq!(field.field.composed_letter('a'), None);
    field.keys(" ");
    assert_eq!(field.field.composed_letter('c'), None);
}

#[test]
fn a_composed_word_gets_no_capital_where_capitals_are_off() {
    let _one = with_stored("InputMethod\tTelex\n");
    let mut field = Box::new();
    field.lagging = true;
    field.keys("a. ");
    assert_eq!(field.field.composed_letter('b'), None);
}

#[test]
fn a_composed_word_is_fixed_but_gets_no_guessed_marks() {
    let _g = guessing((Some(1), Some(1)));
    assert_eq!(composed(&mut Console::new(), "otoi "), "tôi ");
    // The usual route guesses "có" here: it knows the sentence.
    assert_eq!(composed(&mut Console::new(), "khong co "), "khong co ");
}

#[test]
fn a_key_typed_after_the_space_moves_back_to_its_word() {
    let moved = [("truowc s", "trước ", "truowc s"), ("x 😀 truowc s", "x 😀 trước ", "x 😀 truowc s"), ("nguoif wddi ", "người đi ", "người wddi ")];
    {
        let _g = guessing((None, None));
        assert_eq!(typed("truowc s"), "truowc s");
    }
    let _g = guessing(FIX);
    for (keys, shown, back) in moved {
        let mut field = Box::new();
        assert_eq!(field.keys(keys), shown);
        // Backspace right after brings back what was typed.
        assert_eq!(field.backspace(), back);
    }
    // The letter turns out to start the next word.
    assert_eq!(typed("truowc sddi "), "trước đi ");
    assert_eq!(typed("truowc sao "), "trước sao ");
    // Shift+Space may be a command: nothing moves over it.
    let mut field = Box::new();
    field.keys("truowc");
    field.shift = true;
    field.keys(" ");
    field.shift = false;
    assert_eq!(field.keys("s"), "truowc s");
    // Not where the text read may be behind, nor where nothing is brought back.
    for place in 0..3 {
        let mut field = Box::new();
        (field.lagging, field.terminal, field.address_bar) = (place != 1, place == 1, place == 2);
        assert_eq!(field.keys("truowc s"), "truowc s", "place {place}");
    }
}

#[test]
fn a_key_moved_back_that_does_not_show_stops_the_edits() {
    let _g = guessing(FIX);
    let mut field = Box::new();
    field.keys("truowc ");
    field.drops_edits = true;
    // The edit may still land: the key is not typed again.
    assert_eq!(field.keys("s"), "truowc ");
    field.drops_edits = false;
    assert_eq!(field.keys("s ddi "), "truowc s ddi ");
}

/// `|` is the caret, put there by an arrow or a click. The keys, each with what it leaves; None
/// where the key is typed as a letter.
fn in_word(place: &str, keys: &str, change: impl Fn(&mut Reading)) -> String {
    let (before, after) = place.split_once('|').unwrap();
    let (mut before, mut after) = (before.to_owned(), after.to_owned());
    let mut field = Field::new();
    field.moved();
    for ch in keys.chars() {
        let mut reading = Reading {
            secure_input: Answer::No,
            password: Answer::No,
            document_access: Answer::Yes,
            selection: Some((before.encode_utf16().count() as u64, 0)),
            before: Some(&before),
            after: Some(after.chars().next()),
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
        change(&mut reading);
        let Some(edit) = field.in_word(ch, &reading, &after, false) else {
            assert_eq!(field.key(Key::Char(ch), &reading), Outcome::Pass);
            before.push(ch);
            continue;
        };
        let units: Vec<u16> = before.encode_utf16().collect();
        before = String::from_utf16(&units[..units.len() - edit.before_utf16]).unwrap() + &edit.before;
        let units: Vec<u16> = after.encode_utf16().collect();
        after = edit.after + &String::from_utf16(&units[edit.after_utf16..]).unwrap();
    }
    format!("{before}|{after}")
}

#[test]
fn a_tone_key_in_mid_word_changes_the_tone_and_keeps_the_caret() {
    let _one = with("Telex", false);
    let typed = |place: &str, keys: &str| in_word(place, keys, |_| ());
    assert_eq!(typed("x nh|anh y", "s"), "x nh|ánh y");
    assert_eq!(typed("😀 nh|anh", "s"), "😀 nh|ánh");
    assert_eq!(typed("hoa|n.", "f"), "hoà|n.");
    // Another tone, and none.
    assert_eq!(typed("nh|anh", "sf"), "nh|ành");
    assert_eq!(typed("nh|ánh", "z"), "nh|anh");
    // The same key again takes it back and is typed; what follows are letters.
    assert_eq!(typed("nh|anh", "ss"), "nhs|anh");
    assert_eq!(typed("nh|anh", "sss"), "nhss|anh");
    // Typed on at the same spot, a letter is meant; nor is a word that takes no tone changed.
    assert_eq!(typed("|anh", "nhs"), "nhs|anh");
    assert_eq!(typed("str|ng", "s"), "strs|ng");
}

#[test]
fn a_tone_key_in_mid_word_is_a_letter_where_the_text_is_not_to_be_changed() {
    let _one = with("Telex", false);
    let changes: [fn(&mut Reading); 6] = [
        |r| r.terminal = true,
        |r| r.address_bar = true,
        |r| r.keeps_old_answer = true,
        |r| r.password = Answer::Yes,
        |r| r.secure_input = Answer::Yes,
        |r| r.before = None,
    ];
    for (place, change) in changes.into_iter().enumerate() {
        assert_eq!(in_word("nh|anh", "s", change), "nhs|anh", "place {place}");
    }
    assert_eq!(in_word("/nh|anh", "s", |_| ()), "/nhs|anh");
}

#[test]
fn a_tap_after_the_first_letter_keeps_it_in_a_field_just_emptied() {
    let _one = with("Telex", false);
    for (typed, want) in [("a~s x", "as x"), ("a~sf x", "asf x"), ("as x", "á x"), ("a~ as ", "a á ")] {
        let mut field = Box::new();
        field.lagging = true;
        field.keys("cu");
        field.field.erased();
        field.text.clear();
        let mut parts = typed.split('~');
        field.keys(parts.next().unwrap());
        for part in parts {
            tap(&mut field, TapKey::Ctrl);
            field.keys(part);
        }
        assert_eq!(field.text, want, "{typed}");
    }
}

const STK: &str = "vn\tViệt Nam\n\t1\tstk\tNgân hàng\\n\\nSố 0\n\t2\tđc\tmột\\nhai\n\t3\ta1\tba\\nbốn\n";

impl Box {
    /// What a Space now would write out where several lines may be written.
    fn template(&mut self, change: impl Fn(&mut Reading)) -> Option<(usize, String)> {
        let before = self.text.clone();
        let mut reading = Reading {
            secure_input: Answer::No,
            password: if self.password { Answer::Yes } else { Answer::No },
            document_access: Answer::Yes,
            selection: Some((before.encode_utf16().count() as u64, 0)),
            before: Some(&before),
            after: Some(None),
            distrusted: false,
            terminal: self.terminal,
            hidden_input: Answer::No,
            browser: self.lagging,
            lagging: self.lagging,
            idle: false,
            keeps_old_answer: false,
            address_bar: self.address_bar,
            shift: false,
        };
        change(&mut reading);
        self.field.template(&reading).map(|t| (t.delete_utf16, t.lines))
    }
}

#[test]
fn a_template_is_offered_at_the_space() {
    let _table = with_macros(true, true, STK);
    for lagging in [false, true] {
        let mut field = Box::new();
        field.lagging = lagging;
        field.keys("chaof stk");
        assert_eq!(field.template(|_| {}), Some((3, "Ngân hàng\n\nSố 0".into())), "{lagging}");
        // The shell wrote it: the text goes on after it.
        field.text = "chào Ngân hàng\n\nSố 0 ".into();
        assert!(field.keys("vieejt vn ").ends_with("Số 0 việt Việt Nam "), "{}", field.text);
        let mut field = Box::new();
        field.lagging = lagging;
        field.keys("ddc");
        assert_eq!(field.template(|_| {}), Some((2, "một\nhai".into())), "{lagging}");
        let mut field = Box::new();
        field.lagging = lagging;
        field.keys("a1");
        assert_eq!(field.template(|_| {}), Some((2, "ba\nbốn".into())), "{lagging}");
    }
}

#[test]
fn a_template_is_not_offered_where_it_could_do_harm() {
    let _table = with_macros(true, true, STK);
    let offered = |keys: &str, setup: fn(&mut Box), change: fn(&mut Reading)| {
        let mut field = Box::new();
        setup(&mut field);
        field.keys(keys);
        field.template(change).is_some()
    };
    assert!(offered("stk", |_| {}, |_| {}));
    assert!(!offered("stk", |f| f.terminal = true, |_| {}));
    assert!(!offered("stk", |f| f.address_bar = true, |_| {}));
    assert!(!offered("stk", |f| f.password = true, |_| {}));
    assert!(!offered("stk", |_| {}, |r| r.secure_input = Answer::Yes));
    assert!(!offered("stk", |_| {}, |r| r.selection = Some((3, 2))));
    assert!(!offered("stk", |_| {}, |r| r.after = Some(Some('a'))));
    assert!(!offered("stk", |_| {}, |r| r.shift = true));
    // Part of a word, a path, one kept as typed by a tap, one of a single line, none at all.
    assert!(!offered("mstk", |_| {}, |_| {}));
    assert!(!offered("/stk", |_| {}, |_| {}));
    assert!(!offered("vn", |_| {}, |_| {}));
    assert!(!offered("", |_| {}, |_| {}));
    let mut field = Box::new();
    field.keys("stk");
    tap(&mut field, TapKey::Ctrl);
    assert_eq!(field.template(|_| {}), None);
    // An answer from before the last key, or after a pause.
    assert!(!offered("stkk", |f| f.lagging = true, |r| (r.before, r.selection) = (Some("stk"), Some((3, 0)))));
    assert!(!offered("stk", |f| f.lagging = true, |r| r.idle = true));
}

#[test]
fn a_template_nobody_asked_for_stays_as_typed() {
    let _table = with_macros(true, true, STK);
    assert_eq!(typed("stk vn "), "stk Việt Nam ");
    assert_eq!(typed("a1 "), "a1 ");
    drop(_table);
    let _table = with_macros(false, true, STK);
    let mut field = Box::new();
    field.keys("stk");
    assert_eq!(field.template(|_| {}), None);
}

#[test]
fn a_template_is_offered_after_a_pause_too() {
    let _table = with_macros(true, true, STK);
    for lagging in [false, true] {
        for (keys, gone) in [("stk", 3), ("a1", 2), ("ddc", 2)] {
            let mut field = Box { lagging, ..Box::new() };
            field.field.moved();
            field.idle_key(keys.chars().next().unwrap());
            field.keys(&keys[1..]);
            assert!(!lagging || field.field.template_due(), "{keys}");
            assert_eq!(field.template(|_| {}).map(|t| t.0), Some(gone), "{keys} {lagging}");
        }
        // In the middle of a word it is no abbreviation.
        let mut field = Box { lagging, text: "x".into(), ..Box::new() };
        field.field.moved();
        field.idle_key('a');
        field.keys("1");
        assert_eq!(field.template(|_| {}), None, "{lagging}");
        field.keys(" vn");
        assert!(!field.field.template_due(), "one line only");
    }
}

//! An application that shows keys and edits some keys after they were typed.

use super::*;
use std::collections::VecDeque;

enum Op {
    Type(char),
    Edit(u64, usize, String),
}

struct Slow {
    field: Field,
    /// What the application shows, and what it has yet to do.
    text: String,
    queue: VecDeque<Op>,
    lagging: bool,
    /// The most a question about the text before the caret may ask for.
    most: usize,
    /// Answers as Chrome does while it is busy, measured on an Intel Mac.
    muddled: bool,
    /// Answers as VS Code does: after an edit with the text before it, until a key shows.
    keeps_old: bool,
    old: Option<String>,
}

fn utf16(s: &str) -> usize {
    s.encode_utf16().count()
}

impl Slow {
    fn new(lagging: bool) -> Self {
        Self { field: Field::new(), text: String::new(), queue: VecDeque::new(), lagging, most: usize::MAX, muddled: false, keeps_old: false, old: None }
    }

    fn show(&mut self, left: usize) {
        while self.queue.len() > left {
            match self.queue.pop_front().unwrap() {
                Op::Type(ch) => {
                    self.text.push(ch);
                    self.old = None;
                }
                Op::Edit(at, delete, insert) => {
                    let all: Vec<u16> = self.text.encode_utf16().collect();
                    assert_eq!(at as usize, all.len(), "an edit whose place is not where the text ends");
                    if self.keeps_old && self.old.is_none() {
                        self.old = Some(self.text.clone());
                    }
                    self.text = String::from_utf16(&all[..all.len() - delete]).unwrap() + &insert;
                }
            }
        }
    }

    /// The last `units` before the caret, nothing when that is more than the application gives.
    fn read(&self, units: usize) -> (Option<String>, u64) {
        let mut shown = self.old.as_ref().unwrap_or(&self.text).clone();
        match self.queue.front() {
            // The newest key stands before the last letter, the caret where it was.
            Some(Op::Type(_)) if self.muddled && shown.pop().is_some() => {
                let keys = self.queue.iter().map_while(|op| if let Op::Type(ch) = op { Some(*ch) } else { None });
                shown.extend(keys.last());
            }
            // The keys typed after an edit are there before the edit is.
            Some(Op::Edit(..)) if self.muddled => shown.extend(self.queue.iter().skip(1).map_while(|op| match op {
                Op::Type(ch) => Some(*ch),
                Op::Edit(..) => None,
            })),
            _ => {}
        }
        let all: Vec<u16> = shown.encode_utf16().collect();
        let take = units.min(all.len());
        let text = (take <= self.most).then(|| String::from_utf16_lossy(&all[all.len() - take..]));
        (text, all.len() as u64)
    }

    /// One key, with `left` earlier ones not shown yet.
    fn key(&mut self, key: Key, left: usize) {
        self.show(left);
        let (before, caret) = self.read(READ_UTF16);
        let reading = Reading {
            secure_input: Answer::No,
            password: Answer::No,
            document_access: Answer::Yes,
            selection: Some((caret, 0)),
            before: before.as_deref(),
            after: match self.queue.front() {
                Some(Op::Type(_)) if self.muddled => Some(self.text.chars().last()),
                _ if self.lagging => None,
                _ => Some(None),
            },
            distrusted: false,
            terminal: false,
            hidden_input: Answer::No,
            browser: self.lagging,
            lagging: self.lagging,
            idle: false,
            keeps_old_answer: self.keeps_old,
            address_bar: false,
            shift: false,
        };
        let typed = if let Key::Char(ch) = key { ch } else { '\n' };
        match self.field.key(key, &reading) {
            Outcome::Pass => self.queue.push_back(Op::Type(typed)),
            Outcome::Replace(edit) => {
                self.queue.push_back(Op::Edit(caret, edit.delete_utf16, edit.insert.clone()));
                if edit.pass_key {
                    self.queue.push_back(Op::Type(typed));
                }
                let (back, at) = self.read(edit.read_back_utf16);
                assert_ne!(self.field.written(back.as_deref(), Some(at)), Written::Unconfirmed);
            }
        }
    }

    fn keys(&mut self, keys: &str, left: usize) {
        for ch in keys.chars() {
            self.key(Key::Char(ch), left);
        }
    }
}

const KEYS: &str = "ddaay laf nooji dung tieesng Vieejt nhuwng issue vaaxn bij looxi, mifnh ddang gox ";
const TEXT: &str = "đây là nội dung tiếng Việt nhưng issue vẫn bị lỗi, mình đang gõ ";

#[test]
fn an_application_some_keys_behind_gets_every_mark_once_it_caught_up() {
    for lagging in [false, true] {
        for every in 1..12 {
            for left in 0..=every.min(6) {
                let mut slow = Slow::new(lagging);
                for (i, ch) in KEYS.chars().enumerate() {
                    // Busy most of the time, up to date at every so many keys.
                    slow.key(Key::Char(ch), if i % every == 0 { 0 } else { left });
                }
                slow.keys("a", 0);
                slow.show(0);
                assert_eq!(slow.text, format!("{TEXT}a"), "lagging {lagging}, {left} behind, caught up every {every}");
                assert!(!slow.field.banned());
            }
        }
    }
}

#[test]
fn an_application_that_keeps_its_old_answer_gets_every_mark_too() {
    for muddled in [false, true] {
        for every in 1..12 {
            for left in 0..=every.min(6) {
                let mut slow = Slow::new(true);
                slow.keeps_old = true;
                slow.muddled = muddled;
                // An English word can lose a letter to answers this muddled, by Chrome's rule too.
                let of = |all: &str| if muddled { all.replace("issue ", "") } else { all.to_owned() };
                for (i, ch) in of(KEYS).chars().enumerate() {
                    slow.key(Key::Char(ch), if i % every == 0 { 0 } else { left });
                }
                slow.keys("a", 0);
                slow.show(0);
                assert_eq!(slow.text, format!("{}a", of(TEXT)), "muddled {muddled}, {left} behind, caught up every {every}");
                assert!(!slow.field.banned());
            }
        }
    }
}

#[test]
fn a_late_edit_is_no_ban_where_the_old_answer_is_kept() {
    // Measured in VS Code: the n is there before the edit that made ò.
    let mut slow = Slow::new(true);
    slow.keeps_old = true;
    slow.muddled = true;
    slow.keys("dof", 0);
    slow.key(Key::Char('n'), 1);
    slow.key(Key::Char('g'), 2);
    assert!(!slow.field.banned());
    slow.keys(" ddaay ", 0);
    slow.show(0);
    assert_eq!(slow.text, "dòng đây ");
}

#[test]
fn an_edit_shown_after_more_keys_is_no_lost_edit() {
    let mut slow = Slow::new(false);
    slow.keys("vie", 0);
    slow.key(Key::Char('e'), 0);
    let serial = slow.field.edit_serial();
    slow.keys("jt", 3);
    slow.show(0);
    assert_eq!(slow.text, "viêjt");
    let (back, at) = slow.read(3);
    assert!(slow.field.settle(serial, back.as_deref(), Some(at)));
    slow.keys(" ", 0);
    slow.show(0);
    assert_eq!(slow.text, "việt ");
}

#[test]
fn enter_writes_the_marks_the_line_was_owed() {
    let mut slow = Slow::new(false);
    slow.keys("vieejt", 3);
    slow.key(Key::Enter, 0);
    slow.show(0);
    assert_eq!(slow.text, "việt\n");
}

#[test]
fn enter_before_an_edit_shows_leaves_nothing_to_judge() {
    let mut slow = Slow::new(false);
    slow.keys("as", 0);
    let serial = slow.field.edit_serial();
    slow.key(Key::Enter, 1);
    slow.show(0);
    slow.text.clear();
    assert!(slow.field.settle(serial, Some(""), Some(0)));
    slow.keys("as", 0);
    slow.show(0);
    assert_eq!(slow.text, "á");
}

#[test]
fn a_key_the_application_ignored_costs_no_mark() {
    // "i" in vim types nothing and moves nothing.
    let mut slow = Slow::new(false);
    slow.key(Key::Char('i'), 0);
    slow.queue.clear();
    slow.keys("vieejt", 0);
    slow.show(0);
    assert_eq!(slow.text, "việt");
}

#[test]
fn text_longer_than_a_browser_hands_out_gets_marks() {
    let mut slow = Slow::new(true);
    slow.most = 100;
    slow.keys(&KEYS.repeat(3), 0);
    slow.show(0);
    assert_eq!(slow.text, TEXT.repeat(3));
}

#[test]
fn an_edit_is_read_back_no_longer_than_a_browser_hands_out() {
    let mut slow = Slow::new(false);
    slow.keys(&"abc ".repeat(40), 0);
    slow.keys("a", 0);
    let (before, caret) = {
        slow.show(0);
        slow.read(READ_UTF16)
    };
    let before = before.unwrap();
    slow.field.pending = Some(Pending {
        serial: 1,
        lagging: false,
        expect: format!("{before}{}", "😀".repeat(20)),
        caret,
        was: before,
        was_caret: caret,
        late: false,
        line_end: None,
    });
    let mut outcome = Outcome::Replace(Edit {
        delete_utf16: 0,
        delete_after_utf16: 0,
        insert: "😀".repeat(20),
        read_back_utf16: READ_UTF16 + 40,
        pass_key: false,
    });
    slow.field.shorten_read_back(&mut outcome);
    let expect = &slow.field.pending.as_ref().unwrap().expect;
    let Outcome::Replace(edit) = outcome else { unreachable!() };
    assert_eq!(edit.read_back_utf16, utf16(expect));
    assert!(edit.read_back_utf16 <= READ_UTF16 && expect.ends_with(&"😀".repeat(20)));
}

#[test]
fn an_application_always_a_key_behind_is_found_again_after_a_word() {
    let mut slow = Slow::new(true);
    // The first word is not followed: the caret may be anywhere.
    slow.field.moved();
    slow.keys("abc ddaay laf tieesng", 1);
    slow.keys(" ", 0);
    slow.show(0);
    assert_eq!(slow.text, "abc đây là tiếng ");
}

#[test]
fn another_text_with_the_same_end_is_not_taken_for_the_keys() {
    let mut slow = Slow::new(true);
    slow.text = "xin tie".into();
    slow.field.moved();
    slow.keys("eejt ", 0);
    slow.show(0);
    assert_eq!(slow.text, "xin tieeejt ");
}

#[test]
fn a_key_shown_before_the_last_letter_is_waited_for() {
    let mut slow = Slow::new(true);
    slow.muddled = true;
    slow.keys("xin n", 0);
    slow.key(Key::Char('o'), 0);
    // Shows "xin o", the caret behind it.
    slow.key(Key::Char('o'), 1);
    assert_eq!(slow.field.refusal(), Some(Refusal::EditPending));
    slow.keys("ji ", 0);
    slow.show(0);
    assert_eq!(slow.text, "xin nội ");
}

#[test]
fn keys_shown_before_the_edit_are_waited_for() {
    let mut slow = Slow::new(true);
    slow.muddled = true;
    slow.keys("xin noo", 0);
    slow.key(Key::Char('j'), 1);
    // Shows "xin nooj": the edit that made "nô" is still to come.
    slow.key(Key::Char('i'), 2);
    assert_eq!(slow.field.refusal(), Some(Refusal::EditPending));
    slow.keys(" ", 0);
    slow.show(0);
    assert_eq!(slow.text, "xin nội ");
}

#[test]
fn an_edit_the_page_dropped_is_not_waited_for_without_end() {
    let mut slow = Slow::new(true);
    slow.keys("xin noo", 0);
    slow.queue.clear();
    slow.keys("j laf mootj cais gif ddos ddaays", 0);
    slow.show(0);
    assert!(slow.text.starts_with("xin noj "), "{}", slow.text);
    assert!(slow.text.ends_with("đấy"), "{}", slow.text);
}

/// Whatever an application shows and when, an edit is only made on the text it was decided on.
#[test]
fn no_edit_goes_to_the_wrong_place_at_any_pace() {
    let mut seed = 1u64;
    let mut below = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for run in 0..300 {
        let mut slow = Slow::new(true);
        slow.muddled = run % 3 != 0;
        let most = 1 + below(7);
        let mut left = 0;
        for ch in KEYS.chars() {
            // Not covered: a click while keys have yet to show, which forgets them.
            if below(60) == 0 && slow.queue.is_empty() {
                slow.field.moved();
            }
            left = below(most).min(left + 1);
            slow.key(Key::Char(ch), left as usize);
        }
        slow.show(0);
    }
}

#[test]
fn a_key_out_of_place_is_not_taken_for_the_start_of_a_word() {
    let mut slow = Slow::new(true);
    slow.muddled = true;
    slow.text = "xin bi".into();
    slow.keys("j l", 9);
    // Everything remembered is lost with keys still to come.
    slow.field.moved();
    for (ch, left) in "ooxi, mifnh ".chars().zip([3, 3, 4, 4, 4, 4, 5, 2, 2, 0, 0, 0]) {
        slow.key(Key::Char(ch), left);
    }
    slow.show(0);
    assert_eq!(slow.text, "xin bij looxi, mình ");
}

#[test]
fn a_word_written_late_is_not_fixed_as_nothing_brings_it_back() {
    let mut slow = Slow::new(false);
    slow.keys("choor ", 0);
    slow.show(0);
    assert_eq!(slow.text, "chỗ ");
    slow.keys("choor", 5);
    slow.keys(" ", 0);
    slow.show(0);
    assert_eq!(slow.text, "chỗ chổ ");
}

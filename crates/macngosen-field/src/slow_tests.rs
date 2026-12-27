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
}

fn utf16(s: &str) -> usize {
    s.encode_utf16().count()
}

impl Slow {
    fn new(lagging: bool) -> Self {
        Self { field: Field::new(), text: String::new(), queue: VecDeque::new(), lagging, most: usize::MAX }
    }

    fn show(&mut self, left: usize) {
        while self.queue.len() > left {
            match self.queue.pop_front().unwrap() {
                Op::Type(ch) => self.text.push(ch),
                Op::Edit(at, delete, insert) => {
                    let all: Vec<u16> = self.text.encode_utf16().collect();
                    assert_eq!(at as usize, all.len(), "an edit decided on text that was not shown");
                    self.text = String::from_utf16(&all[..all.len() - delete]).unwrap() + &insert;
                }
            }
        }
    }

    /// The last `units` before the caret, nothing when that is more than the application gives.
    fn read(&self, units: usize) -> (Option<String>, u64) {
        let all: Vec<u16> = self.text.encode_utf16().collect();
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
            after: if self.lagging { None } else { Some(None) },
            distrusted: false,
            terminal: false,
            hidden_input: Answer::No,
            browser: self.lagging,
            lagging: self.lagging,
            idle: false,
            keeps_old_answer: false,
            address_bar: false,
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

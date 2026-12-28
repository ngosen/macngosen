//! The C interface the Swift shell calls. Text crosses as UTF-16, the units
//! macOS counts in. Every call for one field comes from one thread.

use crate::pressed::Pressed;
use crate::console::{Console, Sent};
use crate::memory::PasswordMemory;
use crate::standin::StandIn;
use crate::{Answer, Edit, Field, Key, Outcome, Reading, Written, tty};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub const ABI_VERSION: u32 = 44;
/// Returned by [`mnf_key`]: the key goes to the application.
pub const PASS: i32 = 0;
/// Returned by [`mnf_key`]: make the edit in `out`, then call [`mnf_written`].
pub const REPLACE: i32 = 1;
/// A null pointer, a bad value, or a failure inside: treat as [`PASS`].
pub const ERROR: i32 = -1;

/// `MnfReading::key_kind`.
pub const KEY_CHAR: u8 = 0;
pub const KEY_ENTER: u8 = 1;
/// Backspace, asked only when [`mnf_can_take_back`] says so: an edit that brings back what the
/// last word end changed, or [`PASS`] for a Backspace that erases as usual.
pub const KEY_BACKSPACE: u8 = 2;
/// A tap of the lock key, which types nothing.
pub const KEY_LOCK: u8 = 3;

/// Answers are 0 for no, 1 for yes, anything else for unknown.
#[repr(C)]
pub struct MnfReading {
    pub secure_input: u8,
    pub password: u8,
    pub document_access: u8,
    /// 0 when the field gives no caret position.
    pub has_selection: u8,
    pub caret: u64,
    pub selection_len: u64,
    /// The text ending at the caret, null when it cannot be read.
    pub before: *const u16,
    pub before_len: usize,
    /// 0: cannot be read. 1: nothing after the caret. 2: `after` holds it.
    pub after_state: u8,
    pub after: u32,
    /// Not 0 when the application is known to describe its text wrongly.
    pub distrusted: u8,
    /// Not 0 when the application is a terminal.
    pub terminal: u8,
    /// Whether a terminal of the application hides typed input: 0 no, 1 yes,
    /// anything else unknown.
    pub hidden_input: u8,
    /// Not 0 for a browser where no answer about the character after the
    /// caret means the end of the text.
    pub browser: u8,
    /// Not 0 for an application whose answers lag behind its text.
    pub lagging: u8,
    /// Not 0 when no key went through the session for a while.
    pub idle: u8,
    /// Not 0 when the application answers with the old text after an edit
    /// until a key goes through to it.
    pub keeps_old_answer: u8,
    /// Not 0 when the focused box is known to be a browser's address bar.
    pub address_bar: u8,
    /// Not 0 when Shift is down.
    pub shift: u8,
}

#[repr(C)]
pub struct MnfEdit {
    pub delete_utf16: usize,
    pub delete_after_utf16: usize,
    /// Owned by this library: give it back with [`mnf_edit_free`].
    pub insert: *mut u16,
    pub insert_len: usize,
    pub read_back_utf16: usize,
    pub pass_key: u8,
}

fn answer(v: u8) -> Answer {
    match v {
        0 => Answer::No,
        1 => Answer::Yes,
        _ => Answer::Unknown,
    }
}

/// The text of a buffer the shell read. A window can start or end inside a
/// surrogate pair: half a pair at either end is dropped, any other bad unit
/// makes the text unreadable.
unsafe fn text(ptr: *const u16, len: usize) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut units = unsafe { std::slice::from_raw_parts(ptr, len) };
    if units.first().is_some_and(|u| (0xDC00..0xE000).contains(u)) {
        units = &units[1..];
    }
    String::from_utf16(units).ok()
}

fn guard(f: impl FnOnce() -> i32) -> i32 {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(ERROR)
}

#[unsafe(no_mangle)]
pub extern "C" fn mnf_abi_version() -> u32 {
    ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn mnf_new() -> *mut Field {
    catch_unwind(|| Box::into_raw(Box::new(Field::new()))).unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `field` is null or came from [`mnf_new`] and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_free(field: *mut Field) {
    if !field.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(field) })));
    }
}

/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_activated(field: *mut Field) {
    if let Some(field) = unsafe { field.as_mut() } {
        guard(|| {
            field.activated();
            0
        });
    }
}

/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_moved(field: *mut Field) {
    if let Some(field) = unsafe { field.as_mut() } {
        guard(|| {
            field.moved();
            0
        });
    }
}

/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_template_due(field: *const Field) -> u8 {
    let Some(field) = (unsafe { field.as_ref() }) else { return 0 };
    (guard(|| i32::from(field.template_due())) == 1) as u8
}

/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_erased(field: *mut Field) {
    if let Some(field) = unsafe { field.as_mut() } {
        guard(|| {
            field.erased();
            0
        });
    }
}

/// The row of the decision table that refused the last key, 0 for none.
/// Numbers are those of [`crate::Refusal`].
///
/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_refusal(field: *const Field) -> u32 {
    unsafe { field.as_ref() }.and_then(Field::refusal).map_or(0, |r| r as u32)
}

/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_password_seen(field: *mut Field) {
    if let Some(field) = unsafe { field.as_mut() } {
        guard(|| {
            field.password_seen();
            0
        });
    }
}

fn read<'a>(r: &MnfReading, before: Option<&'a str>) -> Reading<'a> {
    let after = match r.after_state {
        1 => Some(None),
        2 => char::from_u32(r.after).map(Some),
        _ => None,
    };
    Reading {
        secure_input: answer(r.secure_input),
        password: answer(r.password),
        document_access: answer(r.document_access),
        selection: (r.has_selection != 0).then_some((r.caret, r.selection_len)),
        before,
        after,
        distrusted: r.distrusted != 0,
        terminal: r.terminal != 0,
        hidden_input: answer(r.hidden_input),
        browser: r.browser != 0,
        lagging: r.lagging != 0,
        idle: r.idle != 0,
        keeps_old_answer: r.keeps_old_answer != 0,
        address_bar: r.address_bar != 0,
        shift: r.shift != 0,
    }
}

/// A word changed around the caret. Both texts are given back with [`mnf_edit_free`].
#[repr(C)]
pub struct MnfInWord {
    pub before_utf16: usize,
    pub after_utf16: usize,
    pub before: MnfText,
    pub after: MnfText,
}

/// A key typed right before a letter: [`REPLACE`] when it changes the tone of the word around the
/// caret, else the key is for [`mnf_key`]. `after` is the text from the caret on; `clicked`:
/// whether there was a click since the last key typed.
///
/// # Safety
/// As [`mnf_key`]; `after` points to `after_len` units or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_in_word(
    field: *mut Field,
    key: u32,
    reading: *const MnfReading,
    after: *const u16,
    after_len: usize,
    clicked: u8,
    out: *mut MnfInWord,
) -> i32 {
    let (Some(field), Some(r)) = (unsafe { field.as_mut() }, unsafe { reading.as_ref() }) else { return ERROR };
    if out.is_null() {
        return ERROR;
    }
    guard(|| {
        let (before, after) = unsafe { (text(r.before, r.before_len), text(after, after_len)) };
        let (Some(ch), Some(after)) = (char::from_u32(key), after) else { return PASS };
        let Some(edit) = field.in_word(ch, &read(r, before.as_deref()), &after, clicked != 0) else { return PASS };
        let hand = |text: String| {
            let units = text.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
            let len = units.len();
            MnfText { text: Box::into_raw(units) as *mut u16, len }
        };
        unsafe {
            out.write(MnfInWord {
                before_utf16: edit.before_utf16,
                after_utf16: edit.after_utf16,
                before: hand(edit.before),
                after: hand(edit.after),
            })
        };
        REPLACE
    })
}

/// The template a Space writes out now ([`Field::template`]): [`REPLACE`] when there is one, with
/// `delete_utf16` and the text in `out`, else the Space is for [`mnf_key`]. Nothing is read back.
///
/// # Safety
/// As [`mnf_key`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_template(field: *mut Field, reading: *const MnfReading, out: *mut MnfEdit) -> i32 {
    let (Some(field), Some(r)) = (unsafe { field.as_mut() }, unsafe { reading.as_ref() }) else { return ERROR };
    if out.is_null() {
        return ERROR;
    }
    guard(|| {
        let before = unsafe { text(r.before, r.before_len) };
        let Some(template) = field.template(&read(r, before.as_deref())) else { return PASS };
        let units = template.lines.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
        let insert_len = units.len();
        let insert = Box::into_raw(units) as *mut u16;
        let edit = MnfEdit { delete_utf16: template.delete_utf16, delete_after_utf16: 0, insert, insert_len, read_back_utf16: 0, pass_key: 0 };
        unsafe { out.write(edit) };
        REPLACE
    })
}

/// How a text of several lines goes into the box with the focus ([`crate::several::Lines`]).
/// `focused`: its role and class names, separated by spaces.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_lines(bundle: *const std::ffi::c_char, focused: *const std::ffi::c_char) -> u8 {
    let (bundle, focused) = unsafe { (c_text(bundle), c_text(focused)) };
    crate::several::lines(bundle.unwrap_or(""), focused) as u8
}

/// # Safety
/// As [`mnf_free`]. `reading.before` points to `before_len` units or is
/// null. `out` points to an `MnfEdit`, written only when [`REPLACE`] is
/// returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_key(
    field: *mut Field,
    key_kind: u8,
    key: u32,
    reading: *const MnfReading,
    out: *mut MnfEdit,
) -> i32 {
    let (Some(field), Some(r)) = (unsafe { field.as_mut() }, unsafe { reading.as_ref() }) else { return ERROR };
    if out.is_null() {
        return ERROR;
    }
    guard(|| {
        let key = match (key_kind, char::from_u32(key)) {
            (KEY_ENTER, _) => Some(Key::Enter),
            (KEY_CHAR, Some(c)) => Some(Key::Char(c)),
            (KEY_BACKSPACE | KEY_LOCK, _) => None,
            _ => return ERROR,
        };
        let before = unsafe { text(r.before, r.before_len) };
        let reading = read(r, before.as_deref());
        let outcome = match key {
            Some(key) => field.key(key, &reading),
            None if key_kind == KEY_LOCK => field.lock_tap(&reading),
            None => field.take_back(&reading).map_or(Outcome::Pass, Outcome::Replace),
        };
        match outcome {
            Outcome::Pass => PASS,
            Outcome::Replace(Edit { delete_utf16, delete_after_utf16, insert, read_back_utf16, pass_key }) => {
                let units = insert.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
                let insert_len = units.len();
                let insert = Box::into_raw(units) as *mut u16;
                unsafe { out.write(MnfEdit { delete_utf16, delete_after_utf16, insert, insert_len, read_back_utf16, pass_key: pass_key as u8 }) };
                REPLACE
            }
        }
    })
}

/// # Safety
/// `insert` and `len` are the fields of an `MnfEdit` from [`mnf_key`], given
/// back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_edit_free(insert: *mut u16, len: usize) {
    if !insert.is_null() {
        let _ = catch_unwind(|| drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(insert, len)) }));
    }
}

/// 1 when the edit is confirmed, 0 when it is not (the field is then
/// banned), 2 when the text is as it was: read again a little later and call
/// [`mnf_settle`].
///
/// # Safety
/// As [`mnf_free`]. `read_back` points to `len` units or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_written(field: *mut Field, read_back: *const u16, len: usize, has_caret: u8, caret: u64) -> i32 {
    let Some(field) = (unsafe { field.as_mut() }) else { return ERROR };
    guard(|| {
        let back = unsafe { text(read_back, len) };
        match field.written(back.as_deref(), (has_caret != 0).then_some(caret)) {
            Written::Unconfirmed => 0,
            Written::Confirmed => 1,
            Written::Late => 2,
        }
    })
}

/// Names the edit just made, for [`mnf_settle`]. 0 for a null field.
///
/// # Safety
/// As [`mnf_written`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_edit_serial(field: *const Field) -> u64 {
    unsafe { field.as_ref() }.map_or(0, Field::edit_serial)
}

/// The second read of a late edit, named by its serial: 1 when it shows or was settled already,
/// 0 when it does not (the field is then banned).
///
/// # Safety
/// As [`mnf_written`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_settle(field: *mut Field, serial: u64, read_back: *const u16, len: usize, has_caret: u8, caret: u64) -> i32 {
    let Some(field) = (unsafe { field.as_mut() }) else { return ERROR };
    guard(|| {
        let back = unsafe { text(read_back, len) };
        field.settle(serial, back.as_deref(), (has_caret != 0).then_some(caret)) as i32
    })
}

/// A look at a late edit before [`mnf_settle`]: 1 when it shows or was settled already, 0 when
/// it does not show yet (nothing changes).
///
/// # Safety
/// As [`mnf_written`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_peek(field: *mut Field, serial: u64, read_back: *const u16, len: usize, has_caret: u8, caret: u64) -> i32 {
    let Some(field) = (unsafe { field.as_mut() }) else { return ERROR };
    guard(|| {
        let back = unsafe { text(read_back, len) };
        field.peek(serial, back.as_deref(), (has_caret != 0).then_some(caret)) as i32
    })
}

/// Text for a terminal, owned by this library: give it back with
/// [`mnf_edit_free`].
#[repr(C)]
pub struct MnfText {
    pub text: *mut u16,
    pub len: usize,
}

#[unsafe(no_mangle)]
pub extern "C" fn mnf_console_new() -> *mut Console {
    catch_unwind(|| Box::into_raw(Box::new(Console::new()))).unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `console` is null or came from [`mnf_console_new`] and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_free(console: *mut Console) {
    if !console.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(console) })));
    }
}

/// Writes how many of the terminals held by application `app` gave each
/// answer (not ours, shows, hides, unreadable) into four counters. Returns 0
/// when they cannot be listed.
///
/// # Safety
/// `out` is null or points to four writable `u32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_tty_census(app: i32, out: *mut u32) -> u8 {
    catch_unwind(|| match (tty::census(app), out.is_null()) {
        (Some(counts), false) => {
            unsafe { std::ptr::copy_nonoverlapping(counts.as_ptr(), out, 4) };
            1
        }
        _ => 0,
    })
    .unwrap_or(0)
}

/// A key that typed this character (a line feed for Enter) went to the application, not to the
/// words followed: they are forgotten, but not that a word started with `/`.
///
/// # Safety
/// As [`mnf_console_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_passed(console: *mut Console, scalar: u32) {
    if let Some(console) = unsafe { console.as_mut() } {
        guard(|| {
            match char::from_u32(scalar) {
                Some(ch) => console.passed(ch),
                None => console.forget(),
            }
            0
        });
    }
}

/// # Safety
/// As [`mnf_console_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_forget(console: *mut Console) {
    if let Some(console) = unsafe { console.as_mut() } {
        guard(|| {
            console.forget();
            0
        });
    }
}

/// # Safety
/// As [`mnf_console_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_erased(console: *mut Console) {
    if let Some(console) = unsafe { console.as_mut() } {
        guard(|| {
            console.erased();
            0
        });
    }
}

/// One key that types `key`. [`REPLACE`]: swallow the key and hand `out` to
/// the terminal. The terminals held by process `app` are asked here whether
/// one hides input.
///
/// # Safety
/// As [`mnf_console_free`]. `out` points to an `MnfText`, written only when
/// [`REPLACE`] is returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_key(console: *mut Console, key: u32, app: i32, out: *mut MnfText) -> i32 {
    let Some(console) = (unsafe { console.as_mut() }) else { return ERROR };
    if out.is_null() {
        return ERROR;
    }
    guard(|| {
        let Some(ch) = char::from_u32(key) else { return ERROR };
        match console.terminal_key(ch, || tty::app_hides_input(app)) {
            Sent::Pass => PASS,
            Sent::Text(text) => {
                let units = text.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
                let len = units.len();
                unsafe { out.write(MnfText { text: Box::into_raw(units) as *mut u16, len }) };
                REPLACE
            }
        }
    })
}

/// Follows the keys pressed for the user in a terminal: see [`Pressed`].
#[unsafe(no_mangle)]
pub extern "C" fn mnf_pressed_new() -> *mut Pressed {
    catch_unwind(|| Box::into_raw(Box::new(Pressed::default()))).unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `pressed` is null or came from [`mnf_pressed_new`] and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_pressed_free(pressed: *mut Pressed) {
    if !pressed.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(pressed) })));
    }
}

/// # Safety
/// As [`mnf_pressed_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_pressed_forget(pressed: *mut Pressed) {
    if let Some(pressed) = unsafe { pressed.as_mut() } {
        let _ = catch_unwind(AssertUnwindSafe(|| pressed.forget()));
    }
}

/// A character of the user's went to the terminal as it is; 0 for a Backspace.
///
/// # Safety
/// As [`mnf_pressed_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_pressed_typed(pressed: *mut Pressed, key: u32) {
    if let Some(pressed) = unsafe { pressed.as_mut() } {
        let _ = catch_unwind(AssertUnwindSafe(|| match (key, char::from_u32(key)) {
            (0, _) => pressed.erased(),
            (_, Some(c)) => pressed.typed(c),
            _ => pressed.forget(),
        }));
    }
}

/// An edit of [`mnf_console_key`]. `leaked`: the character the terminal types for its key all the
/// same, or 0. [`REPLACE`]: press `out` now; [`PASS`]: it follows once the keys due are back.
///
/// # Safety
/// As [`mnf_pressed_free`]. `text` is null or points to `len` readable units, `out` to an `MnfText`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_pressed_edit(pressed: *mut Pressed, leaked: u32, text: *const u16, len: usize, out: *mut MnfText) -> i32 {
    let (Some(pressed), false, Some(text)) = (unsafe { pressed.as_mut() }, out.is_null(), unsafe { units(text, len) }) else {
        return ERROR;
    };
    guard(|| {
        let leaked = if leaked == 0 { None } else { char::from_u32(leaked) };
        unsafe { hand_over(pressed.edit(leaked, &String::from_utf16_lossy(text)), out) }
    })
}

/// A pressed Backspace is back. [`REPLACE`]: it was the last and keys got in between, press `out`.
///
/// # Safety
/// As [`mnf_pressed_free`]. `out` points to an `MnfText`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_pressed_back(pressed: *mut Pressed, out: *mut MnfText) -> i32 {
    let (Some(pressed), false) = (unsafe { pressed.as_mut() }, out.is_null()) else { return ERROR };
    guard(|| unsafe { hand_over(pressed.back(), out) })
}

unsafe fn units<'a>(text: *const u16, len: usize) -> Option<&'a [u16]> {
    (!text.is_null()).then(|| unsafe { std::slice::from_raw_parts(text, len) })
}

unsafe fn hand_over(text: Option<String>, out: *mut MnfText) -> i32 {
    let Some(text) = text else { return PASS };
    let units = text.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
    let len = units.len();
    unsafe { out.write(MnfText { text: Box::into_raw(units) as *mut u16, len }) };
    REPLACE
}

/// The line up to the caret as the terminal shows it after the last key, `len` UTF-16 units;
/// null when it could not be read.
///
/// # Safety
/// As [`mnf_console_free`]. `line` is null or points to `len` readable units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_screen(console: *mut Console, line: *const u16, len: usize) {
    let Some(console) = (unsafe { console.as_mut() }) else { return };
    let line = (!line.is_null()).then(|| String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(line, len) }));
    guard(|| {
        console.screen(line.as_deref());
        0
    });
}

/// Enter goes to a terminal: its line is gone, and the next key starts one. [`REPLACE`], only with
/// an `out`: an English word comes back when `out` is handed over with the Enter.
///
/// # Safety
/// As [`mnf_console_key`], but `out` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_enter(console: *mut Console, app: i32, out: *mut MnfText) -> i32 {
    let Some(console) = (unsafe { console.as_mut() }) else { return ERROR };
    guard(|| {
        if out.is_null() {
            console.new_line();
            return PASS;
        }
        let Some(text) = console.end_line(|| tty::app_hides_input(app)) else { return PASS };
        let units = text.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
        let len = units.len();
        unsafe { out.write(MnfText { text: Box::into_raw(units) as *mut u16, len }) };
        REPLACE
    })
}

/// What kept the last key from rewriting its word in a terminal: 0 nothing, 1 hidden input, 2 its
/// terminals could not be asked.
///
/// # Safety
/// `console` is null or came from [`mnf_console_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_console_kept(console: *const Console) -> u8 {
    match unsafe { console.as_ref() }.and_then(Console::kept) {
        None | Some(Answer::No) => 0,
        Some(Answer::Yes) => 1,
        Some(Answer::Unknown) => 2,
    }
}

/// `mnf_console_key` for a word composed as marked text: the erase
/// characters in `out` shorten the composed word, not the field. `terminal`: 1 in a terminal.
///
/// # Safety
/// As [`mnf_console_key`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_word_key(console: *mut Console, key: u32, terminal: u8, out: *mut MnfText) -> i32 {
    let Some(console) = (unsafe { console.as_mut() }) else { return ERROR };
    if out.is_null() {
        return ERROR;
    }
    guard(|| {
        let Some(ch) = char::from_u32(key) else { return ERROR };
        let no = || Answer::No;
        match if terminal != 0 { console.terminal_key(ch, no) } else { console.key(ch, no) } {
            Sent::Pass => PASS,
            Sent::Text(text) => {
                let units = text.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
                let len = units.len();
                unsafe { out.write(MnfText { text: Box::into_raw(units) as *mut u16, len }) };
                REPLACE
            }
        }
    })
}

/// 1 when rewriting is banned for the session, 0 when not or for a null
/// field.
///
/// # Safety
/// As [`mnf_written`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_banned(field: *const Field) -> u8 {
    unsafe { field.as_ref() }.is_some_and(Field::banned) as u8
}

/// The kind of box whose class list is `classes` (white-space separated,
/// NUL-terminated UTF-8), that holds `held` characters and has its caret
/// at `caret` (negative when it does not say): 0 other, 1 editor,
/// 2 terminal, 3 terminal mirroring the screen. 0 on bad input.
///
/// # Safety
/// `classes` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_box_kind(classes: *const std::ffi::c_char, held: u32, caret: i64) -> u8 {
    if classes.is_null() {
        return 0;
    }
    unsafe { std::ffi::CStr::from_ptr(classes) }.to_str().map_or(0, |classes| crate::electron::kind(classes, held, u32::try_from(caret).ok()) as u8)
}

/// The kind to type by: `told` now and `before` at the last key are as [`mnf_box_kind`] answers,
/// negative when not known; `mid_word` not 0 between two letters of a word. Negative: not known.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_box_settled(told: i8, before: i8, mid_word: u8) -> i8 {
    use crate::electron::Kind;
    let kind = |value| match value {
        0 => Some(Kind::Other),
        1 => Some(Kind::Editor),
        2 => Some(Kind::Terminal),
        3 => Some(Kind::MirroredTerminal),
        _ => None,
    };
    crate::electron::settled(kind(told), kind(before), mid_word != 0).map_or(-1, |kind| kind as i8)
}

/// 1 when `roles` (the role of the focused element, then its ancestors'
/// nearest first, white-space separated) is a browser's address bar; 0
/// otherwise and on bad input.
///
/// # Safety
/// `roles` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_address_bar(roles: *const std::ffi::c_char) -> u8 {
    if roles.is_null() {
        return 0;
    }
    unsafe { std::ffi::CStr::from_ptr(roles) }.to_str().map_or(0, |roles| u8::from(crate::bar::is_address_bar(roles)))
}

/// 1 when a browser window titled `title`, with the focus on an element with
/// `roles` (as for `mnf_address_bar`, empty when none has it), takes keys
/// into a Google Docs document; 0 otherwise and on bad input.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_docs_page(title: *const std::ffi::c_char, roles: *const std::ffi::c_char) -> u8 {
    if title.is_null() || roles.is_null() {
        return 0;
    }
    let (title, roles) = unsafe { (std::ffi::CStr::from_ptr(title), std::ffi::CStr::from_ptr(roles)) };
    match (title.to_str(), roles.to_str()) {
        (Ok(title), Ok(roles)) => u8::from(crate::docs::is_document(title, roles)),
        _ => 0,
    }
}

/// 1 when the user's list of applications to type in without marks
/// (`list`, one entry a line) names `bundle`; 0 otherwise and on bad input.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_plain_app(list: *const std::ffi::c_char, bundle: *const std::ffi::c_char) -> u8 {
    if list.is_null() || bundle.is_null() {
        return 0;
    }
    let text = |pointer| unsafe { std::ffi::CStr::from_ptr(pointer) }.to_str().ok();
    match (text(list), text(bundle)) {
        (Some(list), Some(bundle)) => u8::from(crate::plain::listed(list, bundle)),
        _ => 0,
    }
}

/// The text a pointer names; None for null or what is not UTF-8.
///
/// # Safety
/// `pointer` is null or points to a NUL-terminated string that outlives the answer.
unsafe fn c_text<'a>(pointer: *const std::ffi::c_char) -> Option<&'a str> {
    if pointer.is_null() { None } else { unsafe { std::ffi::CStr::from_ptr(pointer) }.to_str().ok() }
}

fn owned(text: String) -> *mut std::ffi::c_char {
    std::ffi::CString::new(text).unwrap_or_default().into_raw()
}

/// Takes up the settings for the application in front: `stored`, on each line a name of the
/// settings table, a tab and the value, with what the rule of `bundle` among `rules` (the rules
/// of single apps, a line each) changes. What is missing or unknown types by its default.
/// Returns the index of the input method in use there (Telex, VNI, Telex + VNI), plus 128 when the
/// application is switched off.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_settings_app(
    stored: *const std::ffi::c_char,
    rules: *const std::ffi::c_char,
    bundle: *const std::ffi::c_char,
) -> u8 {
    let (stored, rules, bundle) = unsafe { (c_text(stored), c_text(rules), c_text(bundle)) };
    catch_unwind(|| {
        let (method, off) = crate::settings::apply_for(stored.unwrap_or(""), rules.unwrap_or(""), bundle.unwrap_or(""));
        method as u8 | if off { 128 } else { 0 }
    })
    .unwrap_or(0)
}

/// The rules of single apps with one thing changed for `bundle`: `off` (0 or 1; -1 leaves it), or
/// `method` (empty: as all apps; null leaves it). `name` is what to call an app that has no rule
/// yet. A rule that says nothing any more goes unless `keep_empty` is 1. Give the string back to
/// `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_rules_set(
    rules: *const std::ffi::c_char,
    bundle: *const std::ffi::c_char,
    name: *const std::ffi::c_char,
    off: i8,
    method: *const std::ffi::c_char,
    keep_empty: u8,
) -> *mut std::ffi::c_char {
    let (rules, bundle, name, method) = unsafe { (c_text(rules), c_text(bundle), c_text(name), c_text(method)) };
    let rules = rules.unwrap_or("");
    let off = match off {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let changed = catch_unwind(|| {
        macngosen_settings::rule_set(rules, bundle.unwrap_or(""), name.unwrap_or(""), off, method, keep_empty == 1)
    });
    owned(changed.unwrap_or_else(|_| rules.to_owned()))
}

/// The rules of single apps with the charset of `bundle` changed (empty: as all apps). As
/// `mnf_rules_set` otherwise. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_rules_charset(
    rules: *const std::ffi::c_char,
    bundle: *const std::ffi::c_char,
    name: *const std::ffi::c_char,
    charset: *const std::ffi::c_char,
    keep_empty: u8,
) -> *mut std::ffi::c_char {
    let (rules, bundle, name, charset) = unsafe { (c_text(rules), c_text(bundle), c_text(name), c_text(charset)) };
    let rules = rules.unwrap_or("");
    let changed = catch_unwind(|| {
        macngosen_settings::rule_charset(rules, bundle.unwrap_or(""), name.unwrap_or(""), charset.unwrap_or(""), keep_empty == 1)
    });
    owned(changed.unwrap_or_else(|_| rules.to_owned()))
}

/// The rules without the one of `bundle`. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_rules_removed(
    rules: *const std::ffi::c_char,
    bundle: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (rules, bundle) = unsafe { (c_text(rules), c_text(bundle)) };
    let rules = rules.unwrap_or("");
    owned(catch_unwind(|| macngosen_settings::rule_removed(rules, bundle.unwrap_or(""))).unwrap_or_else(|_| rules.to_owned()))
}

/// The rules for the window, as JSON; see `macngosen_settings::rules_json`. Give the string back
/// to `mnf_string_free`.
///
/// # Safety
/// `rules` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_rules_json(rules: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let rules = unsafe { c_text(rules) };
    owned(catch_unwind(|| macngosen_settings::rules_json(rules.unwrap_or(""))).unwrap_or_else(|_| "[]".into()))
}

/// The address that lists the releases.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_update_list() -> *const std::ffi::c_char {
    static LIST: std::sync::OnceLock<std::ffi::CString> = std::sync::OnceLock::new();
    LIST.get_or_init(|| std::ffi::CString::new(macngosen_settings::update::LIST).unwrap_or_default()).as_ptr()
}

/// The newest version in `list`, the answer of that address; empty when it offers none, null when
/// it is no list of releases. Give the string back to `mnf_string_free`.
///
/// # Safety
/// `list` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_update_newest(list: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let Some(list) = (unsafe { c_text(list) }) else { return std::ptr::null_mut() };
    match catch_unwind(|| macngosen_settings::update::newest(list)).unwrap_or(None) {
        Some(version) => owned(version.map(|[a, b, c]| format!("{a}.{b}.{c}")).unwrap_or_default()),
        None => std::ptr::null_mut(),
    }
}

/// `latest` when it is newer than `running`, else null. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_update_offered(latest: *const std::ffi::c_char, running: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (latest, running) = unsafe { (c_text(latest).unwrap_or(""), c_text(running).unwrap_or("")) };
    catch_unwind(|| macngosen_settings::update::offered(latest, running)).unwrap_or(None).map_or(std::ptr::null_mut(), owned)
}

/// The page of a version, null when it is none. Give the string back to `mnf_string_free`.
///
/// # Safety
/// `version` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_update_page(version: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let version = unsafe { c_text(version) }.unwrap_or("");
    catch_unwind(|| macngosen_settings::update::page(version)).unwrap_or(None).map_or(std::ptr::null_mut(), owned)
}

/// 1 when it is time to ask again; both in seconds since 1970, `last` 0 for never.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_update_due(now: u64, last: u64) -> u8 {
    macngosen_settings::update::due(now, last) as u8
}

/// What to store for `name` to mean `value`: a line each of a name, a tab and the value, or of a
/// name alone to remove it. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_setting_change(
    stored: *const std::ffi::c_char,
    name: *const std::ffi::c_char,
    value: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (stored, name, value) = unsafe { (c_text(stored), c_text(name), c_text(value)) };
    owned(catch_unwind(|| macngosen_settings::change(stored.unwrap_or(""), name.unwrap_or(""), value.unwrap_or(""))).unwrap_or_default())
}

/// `text` converted by the Convert settings among `stored`: the line to show under the result, a
/// line break, then the result. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_convert(stored: *const std::ffi::c_char, text: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (stored, text) = unsafe { (c_text(stored), c_text(text)) };
    let done = catch_unwind(|| macngosen_settings::convert(stored.unwrap_or(""), text.unwrap_or("")));
    let (result, status) = done.unwrap_or_else(|_| (String::new(), "Không chuyển được đoạn này.".into()));
    owned(format!("{status}\n{result}"))
}

/// Whether F9 with these modifiers and Control is the key that converts the selection.
///
/// # Safety
/// `stored` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_convert_key(stored: *const std::ffi::c_char, shift: u8, option: u8, command: u8) -> u8 {
    let stored = unsafe { c_text(stored) }.unwrap_or("");
    catch_unwind(|| macngosen_settings::is_convert_key(stored, shift != 0, option != 0, command != 0)).unwrap_or(false) as u8
}

/// The selection `text` converted by the Convert settings, or null when it stays as it is. Give
/// the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_convert_selection(stored: *const std::ffi::c_char, text: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (stored, text) = unsafe { (c_text(stored), c_text(text)) };
    match catch_unwind(|| macngosen_settings::convert_selection(stored.unwrap_or(""), text.unwrap_or(""))) {
        Ok(Some(result)) => owned(result),
        _ => std::ptr::null_mut(),
    }
}

/// The backup file of everything in `state` (lines as `macngosen_settings::backup_text` takes
/// them), or null. `made`: the local time. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_backup(state: *const std::ffi::c_char, made: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (state, made) = unsafe { (c_text(state), c_text(made)) };
    let file = catch_unwind(|| macngosen_settings::backup_text(state.unwrap_or(""), made.unwrap_or("")));
    file.ok().flatten().map_or(std::ptr::null_mut(), owned)
}

/// The backup file `bytes` restored over `state`: "ok", a line break, what to tell the user, a
/// line break and the new state; or "no", a line break and why nothing changed. Give the string
/// back to `mnf_string_free`.
///
/// # Safety
/// `state` and `name` are null or NUL-terminated strings; `bytes` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_restore(
    state: *const std::ffi::c_char,
    bytes: *const u8,
    len: usize,
    name: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (state, name) = unsafe { (c_text(state), c_text(name)) };
    let bytes = if bytes.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(bytes, len) } };
    let done = catch_unwind(|| macngosen_settings::restore_text(state.unwrap_or(""), bytes, name.unwrap_or("")));
    owned(match done {
        Ok(Ok((state, said))) => format!("ok\n{said}\n{state}"),
        Ok(Err(why)) => format!("no\n{why}"),
        Err(_) => "no\nKhông khôi phục được. Mọi thứ vẫn như trước.".into(),
    })
}

/// A restore taken back (`macngosen_settings::undo_restore`): what to tell the user, a line break
/// and the new state. Null when it failed. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_undo_restore(
    before: *const std::ffi::c_char,
    restored: *const std::ffi::c_char,
    now: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (Some(before), Some(restored), Some(now)) = (unsafe { (c_text(before), c_text(restored), c_text(now)) }) else {
        return std::ptr::null_mut();
    };
    match catch_unwind(|| macngosen_settings::undo_restore(before, restored, now)) {
        Ok((state, said)) => owned(format!("{said}\n{state}")),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Takes up the table of abbreviations (a line each: the abbreviation, a tab, its text) as the
/// stored settings switch it. 1 when it is on and has a text of several lines.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_macros(stored: *const std::ffi::c_char, table: *const std::ffi::c_char) -> u8 {
    let (stored, table) = unsafe { (c_text(stored), c_text(table)) };
    let several = catch_unwind(|| {
        let (on, capitalize) = macngosen_settings::macros_on(stored.unwrap_or(""));
        crate::settings::apply_macros(on, capitalize, table.unwrap_or(""));
        on && macngosen_settings::templates::any(table.unwrap_or(""))
    });
    several.unwrap_or(false) as u8
}

/// What the sheet of a template shows, as JSON (`macngosen_settings::templates::view`). `opened`:
/// the abbreviation of the one open, null for a new one. Give the string back to
/// `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_template_view(
    table: *const std::ffi::c_char,
    opened: *const std::ffi::c_char,
    key: *const std::ffi::c_char,
    text: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (table, opened, key, text) = unsafe { (c_text(table), c_text(opened), c_text(key), c_text(text)) };
    let view = catch_unwind(|| macngosen_settings::templates::view(table.unwrap_or(""), opened, key.unwrap_or(""), text.unwrap_or("")));
    owned(view.unwrap_or_default())
}

/// The table with a template saved, as [`mnf_macro_put`] gives it.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_template_put(
    table: *const std::ffi::c_char,
    opened: *const std::ffi::c_char,
    key: *const std::ffi::c_char,
    text: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (table, opened, key, text) = unsafe { (c_text(table), c_text(opened), c_text(key), c_text(text)) };
    let done = catch_unwind(|| macngosen_settings::templates::put(table.unwrap_or(""), opened, key.unwrap_or(""), text.unwrap_or("")));
    done.ok().flatten().map_or(std::ptr::null_mut(), |(table, said)| owned(format!("{said}\n{table}")))
}

/// What the fields over the table of abbreviations show, as JSON
/// (`macngosen_settings::macro_view`). `editing` is null when a line is being added. Give the
/// string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_macro_view(
    table: *const std::ffi::c_char,
    editing: *const std::ffi::c_char,
    key: *const std::ffi::c_char,
    text: *const std::ffi::c_char,
    wanted: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (table, editing, key) = unsafe { (c_text(table), c_text(editing), c_text(key)) };
    let (text, wanted) = unsafe { (c_text(text), c_text(wanted)) };
    let view = catch_unwind(|| {
        macngosen_settings::macro_view(table.unwrap_or(""), editing, key.unwrap_or(""), text.unwrap_or(""), wanted.unwrap_or(""))
    });
    owned(view.unwrap_or_default())
}

/// The table with a line added or changed: what to say, a line break, the table. Null when the
/// line is not usable. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_macro_put(
    table: *const std::ffi::c_char,
    editing: *const std::ffi::c_char,
    key: *const std::ffi::c_char,
    text: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (table, editing, key, text) = unsafe { (c_text(table), c_text(editing), c_text(key), c_text(text)) };
    let done = catch_unwind(|| macngosen_settings::macro_put(table.unwrap_or(""), editing, key.unwrap_or(""), text.unwrap_or("")));
    done.ok().flatten().map_or(std::ptr::null_mut(), |(table, said)| owned(format!("{said}\n{table}")))
}

/// The table without `key`: what to say, a line break, the table. Give the string back to
/// `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_macro_without(table: *const std::ffi::c_char, key: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (table, key) = unsafe { (c_text(table), c_text(key)) };
    let done = catch_unwind(|| macngosen_settings::macro_without(table.unwrap_or(""), key.unwrap_or("")));
    done.map_or(std::ptr::null_mut(), |(table, said)| owned(format!("{said}\n{table}")))
}

/// The table with a file's abbreviations added: "ok", what to say and the table on lines of their
/// own; or "no" and why. Give the string back to `mnf_string_free`.
///
/// # Safety
/// `table` and `name` are null or NUL-terminated strings; `bytes` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_macro_import(
    table: *const std::ffi::c_char,
    bytes: *const u8,
    len: usize,
    name: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (table, name) = unsafe { (c_text(table), c_text(name)) };
    let bytes = if bytes.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(bytes, len) } };
    let done = catch_unwind(|| macngosen_settings::macro_import(table.unwrap_or(""), bytes, name.unwrap_or("")));
    owned(match done {
        Ok(Ok((table, said))) => format!("ok\n{said}\n{table}"),
        Ok(Err(why)) => format!("no\n{why}"),
        Err(_) => "no\nKhông đọc được tệp này. Chưa đổi gì.".into(),
    })
}

/// The table as a file: the one UniKey reads when `unikey` is 1, else a copy that keeps every
/// line. Give the string back to `mnf_string_free`.
///
/// # Safety
/// `table` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_macro_file(table: *const std::ffi::c_char, unikey: u8) -> *mut std::ffi::c_char {
    let table = unsafe { c_text(table) };
    owned(catch_unwind(|| macngosen_settings::macro_file(table.unwrap_or(""), unikey == 1)).unwrap_or_default())
}

/// 1 when a Backspace now may bring back what the last word end changed: ask with
/// [`KEY_BACKSPACE`].
///
/// # Safety
/// As [`mnf_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_can_take_back(field: *const Field) -> u8 {
    unsafe { field.as_ref() }.is_some_and(|field| catch_unwind(std::panic::AssertUnwindSafe(|| field.can_take_back())).unwrap_or(false)) as u8
}

/// Switches the chat abbreviations as the stored settings say. `file`: where those kept as
/// typed are counted (its folder must exist), or null.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_chat(stored: *const std::ffi::c_char, file: *const std::ffi::c_char) {
    let (stored, file) = unsafe { (c_text(stored), c_text(file)) };
    let _ = catch_unwind(|| {
        crate::settings::apply_chat(macngosen_settings::chat_on(stored.unwrap_or("")), file.map(std::path::Path::new));
    });
}

/// Takes up the user's own words (`words`: a line each) when the stored settings switch them on.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_words(stored: *const std::ffi::c_char, words: *const std::ffi::c_char) {
    let (stored, words) = unsafe { (c_text(stored), c_text(words)) };
    let _ = catch_unwind(|| {
        crate::settings::apply_words(macngosen_settings::words_on(stored.unwrap_or("")), words.unwrap_or(""));
    });
}

/// What the box over the user's words shows, as JSON (`macngosen_settings::mine_view`). Give the
/// string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_mine_view(
    stored: *const std::ffi::c_char,
    words: *const std::ffi::c_char,
    typed: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    let (stored, words, typed) = unsafe { (c_text(stored), c_text(words), c_text(typed)) };
    let view = catch_unwind(|| {
        macngosen_settings::mine_view(words.unwrap_or(""), typed.unwrap_or(""), macngosen_settings::words_on(stored.unwrap_or("")))
    });
    owned(view.unwrap_or_default())
}

/// The words with `typed` added: what to say, a line break, the words. Null when it cannot be
/// added. Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_mine_put(words: *const std::ffi::c_char, typed: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (words, typed) = unsafe { (c_text(words), c_text(typed)) };
    let done = catch_unwind(|| macngosen_settings::mine_put(words.unwrap_or(""), typed.unwrap_or("")));
    done.ok().flatten().map_or(std::ptr::null_mut(), |(words, said)| owned(format!("{said}\n{words}")))
}

/// The words without `word`: what to say, a line break, the words. Give the string back to
/// `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_mine_without(words: *const std::ffi::c_char, word: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (words, word) = unsafe { (c_text(words), c_text(word)) };
    let done = catch_unwind(|| macngosen_settings::mine_without(words.unwrap_or(""), word.unwrap_or("")));
    done.map_or(std::ptr::null_mut(), |(words, said)| owned(format!("{said}\n{words}")))
}

/// Takes up what the stored settings ask of the word store (fix mistyped words, guess marks,
/// learn) and opens it when it has something to do: `table` and `names` are the files shipped
/// with the input method, `learned` the file it learns into. Also saves what was learned when
/// a save is due.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_guess(
    stored: *const std::ffi::c_char,
    table: *const std::ffi::c_char,
    names: *const std::ffi::c_char,
    learned: *const std::ffi::c_char,
) {
    let (stored, table, names, learned) = unsafe { (c_text(stored), c_text(table), c_text(names), c_text(learned)) };
    let _ = catch_unwind(|| {
        let [marks, fix, learn, keep] = macngosen_settings::guess_values(stored.unwrap_or(""));
        let options = wingosen_typing::guess_options(Some(marks), Some(fix));
        crate::settings::apply_guess(options, wingosen_typing::learn_on(Some(learn)), wingosen_typing::keep_after(Some(keep)));
        if let (true, Some(table), Some(names), Some(learned)) = (options.any(), table, names, learned) {
            crate::settings::open_store(table.into(), names.into(), learned.into());
        }
        wingosen_typing::save_if_due();
    });
}

/// Saves what the word store learned, as when the user leaves a field.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_learned_save() {
    let _ = catch_unwind(wingosen_typing::save_now);
}

/// The new words the word store learned, as JSON (`macngosen_settings::learned_view`). Give
/// the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_learned_view(
    table: *const std::ffi::c_char,
    names: *const std::ffi::c_char,
    learned: *const std::ffi::c_char,
    wanted: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    use std::path::Path;
    let (table, names, learned, wanted) = unsafe { (c_text(table), c_text(names), c_text(learned), c_text(wanted)) };
    let view = catch_unwind(|| {
        let path = |p: Option<&str>| Path::new(p.unwrap_or("")).to_owned();
        macngosen_settings::learned_view(&path(table), &path(names), &path(learned), wanted.unwrap_or(""))
    });
    owned(view.unwrap_or_default())
}

/// Forgets the learned word `word`, or everything learned when `word` is null: what to say.
/// Give the string back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_learned_forget(
    table: *const std::ffi::c_char,
    names: *const std::ffi::c_char,
    learned: *const std::ffi::c_char,
    word: *const std::ffi::c_char,
) -> *mut std::ffi::c_char {
    use std::path::Path;
    let (table, names, learned, word) = unsafe { (c_text(table), c_text(names), c_text(learned), c_text(word)) };
    let said = catch_unwind(|| {
        let path = |p: Option<&str>| Path::new(p.unwrap_or("")).to_owned();
        match word {
            Some(word) => macngosen_settings::learned_forget(&path(table), &path(names), &path(learned), word),
            None => macngosen_settings::learned_forget_all(&path(learned)),
        }
    });
    owned(said.unwrap_or_default())
}

/// A modifier went down (`down` 1) or up: `key` 1 is Control, 2 Shift, anything else another
/// modifier, which only spoils a tap. 1 when this completes a tap of the lock key alone: then
/// [`mnf_key`] with [`KEY_LOCK`] is due where the field is edited in place, else [`mnf_lock`].
///
/// # Safety
/// `field` is null or a pointer from `mnf_field_new` that was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_modifier(field: *mut Field, key: u8, down: u8, now_ms: u64) -> u8 {
    let Some(field) = (unsafe { field.as_mut() }) else { return 0 };
    let key = match key {
        1 => wingosen_typing::TapKey::Ctrl,
        2 => wingosen_typing::TapKey::Shift,
        _ => wingosen_typing::TapKey::Other,
    };
    catch_unwind(std::panic::AssertUnwindSafe(|| field.modifier(key, down == 1, now_ms))).unwrap_or(false) as u8
}

/// Keeps the word as it is shown, in the field and in the memory of the keys typed.
///
/// # Safety
/// Each pointer is null or came from this library and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_lock(field: *mut Field, console: *mut Console) {
    let (field, console) = unsafe { (field.as_mut(), console.as_mut()) };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        field.into_iter().for_each(Field::lock);
        console.into_iter().for_each(Console::lock);
    }));
}

/// 1 when Z with these modifiers (1 or 0 each; `other`: any but Option) is the key that switches
/// between Vietnamese and English.
///
/// # Safety
/// `stored` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_switch_key(stored: *const std::ffi::c_char, option: u8, other: u8) -> u8 {
    let stored = unsafe { c_text(stored) }.unwrap_or("");
    u8::from(catch_unwind(|| macngosen_settings::is_switch_key(stored, option == 1, other == 1)).unwrap_or(false))
}

/// The modifiers held now (1 or 0 each; `other`: Control or Command), with how many key presses,
/// clicks and scrolls there have been. 1 when this completes a tap of Option and Shift together.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_switch_tap(option: u8, shift: u8, other: u8, inputs: u64, now_ms: u64) -> u8 {
    static TAP: std::sync::Mutex<Option<crate::switch::SwitchTap>> = std::sync::Mutex::new(None);
    let mut tap = TAP.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    u8::from(tap.get_or_insert_default().changed(option == 1, shift == 1, other == 1, inputs, now_ms))
}

/// The machine check as JSON for the window (`macngosen_settings::checks_json`), from the facts
/// it gathered. Give the string back to `mnf_string_free`.
///
/// # Safety
/// `facts` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_checks(facts: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let facts = unsafe { c_text(facts) }.unwrap_or("");
    owned(catch_unwind(|| macngosen_settings::checks_json(facts)).unwrap_or_default())
}

/// The report "Chép thông tin máy" copies (`macngosen_settings::machine_info`). Give the string
/// back to `mnf_string_free`.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_machine_info(facts: *const std::ffi::c_char, stored: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let (facts, stored) = unsafe { (c_text(facts), c_text(stored)) };
    owned(catch_unwind(|| macngosen_settings::machine_info(facts.unwrap_or(""), stored.unwrap_or(""))).unwrap_or_default())
}

/// Every chat abbreviation as JSON (`macngosen_settings::chat_json`). Give the string back to
/// `mnf_string_free`.
///
/// # Safety
/// `file` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_chat_list(file: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let file = unsafe { c_text(file) }.unwrap_or("");
    owned(catch_unwind(|| macngosen_settings::chat_json(std::path::Path::new(file))).unwrap_or_default())
}

/// Keeps the chat abbreviation `key` as typed (`keep` 1) or has it written out again. 1 when
/// the file was changed.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_chat_keep(file: *const std::ffi::c_char, key: *const std::ffi::c_char, keep: u8) -> u8 {
    let (file, key) = unsafe { (c_text(file), c_text(key)) };
    let (Some(file), Some(key)) = (file, key) else { return 0 };
    catch_unwind(|| macngosen_settings::chat_keep(std::path::Path::new(file), key, keep == 1)).unwrap_or(false) as u8
}

/// The chat abbreviations kept as typed, a line each. Give the string back to `mnf_string_free`.
///
/// # Safety
/// `file` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_chat_kept(file: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let file = unsafe { c_text(file) }.unwrap_or("");
    owned(catch_unwind(|| macngosen_settings::chat_kept(std::path::Path::new(file))).unwrap_or_default())
}

/// Makes the kept chat abbreviations exactly those of `keys`, a line each. 1 when done.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_chat_set_kept(file: *const std::ffi::c_char, keys: *const std::ffi::c_char) -> u8 {
    let (file, keys) = unsafe { (c_text(file), c_text(keys)) };
    let Some(file) = file else { return 0 };
    catch_unwind(|| macngosen_settings::chat_set_kept(std::path::Path::new(file), keys.unwrap_or(""))).unwrap_or(false) as u8
}

/// How each setting macOS acts on is stored: its name, a tab, and `number` or `text`, a line each.
/// The string lives as long as the process.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_settings_kinds() -> *const std::ffi::c_char {
    static KINDS: std::sync::OnceLock<std::ffi::CString> = std::sync::OnceLock::new();
    KINDS
        .get_or_init(|| {
            let kinds = catch_unwind(macngosen_settings::kinds).unwrap_or_default();
            std::ffi::CString::new(kinds).unwrap_or_default()
        })
        .as_ptr()
}

/// The pages of the settings window for the stored settings (lines as for `mnf_settings_stored`),
/// as JSON; see `macngosen_settings::pages_json`. The caller gives the string back to
/// `mnf_string_free`.
///
/// # Safety
/// `stored` is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_settings_pages(stored: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let lines = if stored.is_null() { None } else { unsafe { std::ffi::CStr::from_ptr(stored) }.to_str().ok() };
    let json = catch_unwind(|| macngosen_settings::pages_json(lines.unwrap_or(""))).unwrap_or_else(|_| "[]".into());
    std::ffi::CString::new(json).unwrap_or_default().into_raw()
}

/// Frees a string one of the functions here returned.
///
/// # Safety
/// `text` is null or such a pointer, not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_string_free(text: *mut std::ffi::c_char) {
    if !text.is_null() {
        drop(unsafe { std::ffi::CString::from_raw(text) });
    }
}

/// What a stored value of setting `name` means: one of the setting's values, the default when
/// `stored` is null or not one of them. Null when the setting is not offered. The string lives as
/// long as the process.
///
/// # Safety
/// Each pointer is null or points to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_setting_meaning(
    name: *const std::ffi::c_char,
    stored: *const std::ffi::c_char,
) -> *const std::ffi::c_char {
    static MEANINGS: std::sync::Mutex<Vec<&'static std::ffi::CStr>> = std::sync::Mutex::new(Vec::new());
    let text = |pointer: *const std::ffi::c_char| {
        if pointer.is_null() { None } else { unsafe { std::ffi::CStr::from_ptr(pointer) }.to_str().ok() }
    };
    let Some(name) = text(name) else { return std::ptr::null() };
    let stored = text(stored);
    let Ok(Some(meaning)) = catch_unwind(|| macngosen_settings::meaning(name, stored)) else { return std::ptr::null() };
    // The values are few and fixed: each is kept once, so the pointer stays good.
    let mut kept = MEANINGS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(found) = kept.iter().find(|c| c.to_bytes() == meaning.as_bytes()) {
        return found.as_ptr();
    }
    let Ok(owned) = std::ffi::CString::new(meaning) else { return std::ptr::null() };
    let leaked: &'static std::ffi::CStr = Box::leak(owned.into_boxed_c_str());
    kept.push(leaked);
    leaked.as_ptr()
}

/// The process that holds the terminals of application `pid`, or 0.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_tty_holder(pid: i32) -> i32 {
    crate::tty::holder(pid).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn mnf_standin_new() -> *mut StandIn {
    Box::into_raw(Box::new(StandIn::new()))
}

/// # Safety
/// `standin` is null or came from [`mnf_standin_new`] and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_standin_free(standin: *mut StandIn) {
    if !standin.is_null() {
        drop(unsafe { Box::from_raw(standin) });
    }
}

/// Before a key: 0 edit in place, 1 compose, 2 compose over the one
/// character before the caret. A null pointer answers 0.
///
/// # Safety
/// `standin` is null or a live pointer from [`mnf_standin_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_standin_look(standin: *mut StandIn, has_caret: u8, caret: u64, selected: u64, before_chars: usize) -> u8 {
    let Some(standin) = (unsafe { standin.as_mut() }) else { return 0 };
    standin.look((has_caret != 0).then_some(caret), selected, before_chars) as u8
}

/// `mnf_word_key` where the application is composed everywhere: the word end may also write a
/// chat abbreviation out and take the store's changes. `plain_space`: 1 for a space typed without
/// Shift, 0 for any other key and for a space that only stands in for the end of the word.
///
/// # Safety
/// As [`mnf_console_key`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_composed_key(console: *mut Console, key: u32, plain_space: u8, out: *mut MnfText) -> i32 {
    let Some(console) = (unsafe { console.as_mut() }) else { return ERROR };
    if out.is_null() {
        return ERROR;
    }
    guard(|| {
        let Some(ch) = char::from_u32(key) else { return ERROR };
        match console.composed_key(ch, plain_space != 0) {
            Sent::Pass => PASS,
            Sent::Text(text) => {
                let units = text.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
                let len = units.len();
                unsafe { out.write(MnfText { text: Box::into_raw(units) as *mut u16, len }) };
                REPLACE
            }
        }
    })
}

/// 1 when a Backspace now may bring back what the last composed word's end changed.
///
/// # Safety
/// As [`mnf_console_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_composed_can_take_back(console: *const Console) -> u8 {
    unsafe { console.as_ref() }.is_some_and(|c| catch_unwind(AssertUnwindSafe(|| c.can_take_back())).unwrap_or(false)) as u8
}

/// The edit for that Backspace, with the text before the caret: [`REPLACE`] with the units to
/// remove before the caret in `delete` and the text to put there in `out`; the Backspace then
/// goes through. [`PASS`] when there is nothing to bring back.
///
/// # Safety
/// As [`mnf_console_key`]. `before` points to `before_len` UTF-16 units or is null; `delete`
/// points to a `usize`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_composed_take_back(console: *mut Console, before: *const u16, before_len: usize, delete: *mut usize, out: *mut MnfText) -> i32 {
    let Some(console) = (unsafe { console.as_mut() }) else { return ERROR };
    if out.is_null() || delete.is_null() {
        return ERROR;
    }
    let before = unsafe { text(before, before_len) };
    guard(|| {
        let Some((units, insert)) = before.as_deref().and_then(|before| console.take_back(before)) else {
            console.forget();
            return PASS;
        };
        let insert = insert.encode_utf16().collect::<Vec<u16>>().into_boxed_slice();
        let len = insert.len();
        unsafe {
            delete.write(units);
            out.write(MnfText { text: Box::into_raw(insert) as *mut u16, len });
        }
        REPLACE
    })
}

/// A letter or digit that goes into a composed word: the capital to compose in its place, or 0.
///
/// # Safety
/// `field` is null or a live pointer from `mnf_field_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_composed_letter(field: *mut Field, key: u32) -> u32 {
    let Some(field) = (unsafe { field.as_mut() }) else { return 0 };
    let Some(ch) = char::from_u32(key) else { return 0 };
    catch_unwind(AssertUnwindSafe(|| field.composed_letter(ch))).ok().flatten().map_or(0, |c| c as u32)
}

/// 1 when the bundle at `path` is an Electron application. Quick.
///
/// # Safety
/// `path` is null or a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_is_electron(path: *const std::ffi::c_char) -> u8 {
    unsafe { bundle_path(path) }.is_some_and(|p| crate::bundle::is_electron(&p)) as u8
}

/// 1 when the application at `path` is typed into by the rules of Chrome. Reads the whole bundle:
/// not for the thread that handles keys.
///
/// # Safety
/// As [`mnf_is_electron`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_types_like_chrome(path: *const std::ffi::c_char) -> u8 {
    let Some(path) = (unsafe { bundle_path(path) }) else { return 0 };
    catch_unwind(|| crate::bundle::types_like_chrome(&path)).unwrap_or(false) as u8
}

/// # Safety
/// As [`mnf_is_electron`].
unsafe fn bundle_path(path: *const std::ffi::c_char) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let path = (!path.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(path) })?;
    Some(std::ffi::OsStr::from_bytes(path.to_bytes()).into())
}

/// 1 when every word in the application is composed as marked text.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_composes_everywhere(chromium: u8, accessibility: u8) -> u8 {
    crate::standin::composes_everywhere(chromium != 0, accessibility != 0) as u8
}

/// After a key typed as it is; `starts_word` not 0 for a letter that
/// follows a key that was not one.
///
/// # Safety
/// As [`mnf_standin_look`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_standin_typed(standin: *mut StandIn, starts_word: u8) {
    if let Some(standin) = unsafe { standin.as_mut() } {
        standin.typed(starts_word != 0);
    }
}

/// A key went by that is not part of a word.
///
/// # Safety
/// As [`mnf_standin_look`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_standin_broke(standin: *mut StandIn) {
    if let Some(standin) = unsafe { standin.as_mut() } {
        standin.broke();
    }
}

/// Whether a terminal held by application `app` hides typed input: 0 no,
/// 1 yes, 2 unknown.
#[unsafe(no_mangle)]
pub extern "C" fn mnf_app_hides_input(app: i32) -> u8 {
    catch_unwind(|| match tty::app_hides_input(app) {
        Answer::No => 0,
        Answer::Yes => 1,
        Answer::Unknown => 2,
    })
    .unwrap_or(2)
}

/// A memory of password prompts for the whole process. Free with
/// [`mnf_memory_free`].
#[unsafe(no_mangle)]
pub extern "C" fn mnf_memory_new() -> *mut PasswordMemory {
    catch_unwind(|| Box::into_raw(Box::new(PasswordMemory::new()))).unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `memory` is null or came from [`mnf_memory_new`] and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_memory_free(memory: *mut PasswordMemory) {
    if !memory.is_null() {
        drop(unsafe { Box::from_raw(memory) });
    }
}

/// One look at the machine: the application in front and whether it holds
/// Secure Input (0 no, 1 yes, anything else: cannot be told).
///
/// # Safety
/// As [`mnf_memory_free`], and no other call uses `memory` at the same time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_memory_sample(memory: *mut PasswordMemory, front: i32, holds: u8) {
    if let Some(memory) = unsafe { memory.as_mut() } {
        guard(|| {
            memory.sample(front, match holds {
                0 => Answer::No,
                1 => Answer::Yes,
                _ => Answer::Unknown,
            });
            0
        });
    }
}

/// 1 when a session starting in application `app` must start banned. A null
/// memory answers 1.
///
/// # Safety
/// As [`mnf_memory_sample`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mnf_memory_tainted(memory: *const PasswordMemory, app: i32) -> u8 {
    match unsafe { memory.as_ref() } {
        Some(memory) => catch_unwind(AssertUnwindSafe(|| memory.tainted(app) as u8)).unwrap_or(1),
        None => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn one_word_through_the_c_interface() {
        let field = mnf_new();
        let before = units("a");
        let reading = MnfReading {
            secure_input: 0,
            password: 0,
            document_access: 1,
            has_selection: 1,
            caret: 1,
            selection_len: 0,
            before: before.as_ptr(),
            before_len: before.len(),
            after_state: 1,
            after: 0,
            distrusted: 0,
            terminal: 0,
            hidden_input: 0,
            browser: 0,
            lagging: 0,
            idle: 0,
            keeps_old_answer: 0,
            address_bar: 0, shift: 0,
        };
        let mut edit = std::mem::MaybeUninit::<MnfEdit>::uninit();
        unsafe {
            assert_eq!(mnf_key(field, KEY_CHAR, 's' as u32, &reading, edit.as_mut_ptr()), REPLACE);
            let edit = edit.assume_init();
            assert_eq!(edit.delete_utf16, 1);
            assert_eq!(std::slice::from_raw_parts(edit.insert, edit.insert_len), units("á"));
            mnf_edit_free(edit.insert, edit.insert_len);
            let back = units("á");
            assert_eq!(mnf_written(field, back.as_ptr(), back.len(), 1, 1), 1);
            mnf_free(field);
        }
    }

    #[test]
    fn bad_input_is_an_error_not_a_crash() {
        let field = mnf_new();
        let mut edit = std::mem::MaybeUninit::<MnfEdit>::uninit();
        unsafe {
            assert_eq!(mnf_key(field, KEY_CHAR, 's' as u32, std::ptr::null(), edit.as_mut_ptr()), ERROR);
            assert_eq!(mnf_key(std::ptr::null_mut(), KEY_CHAR, 0, std::ptr::null(), edit.as_mut_ptr()), ERROR);
            assert_eq!(mnf_written(std::ptr::null_mut(), std::ptr::null(), 0, 0, 0), ERROR);
            mnf_free(field);
            mnf_free(std::ptr::null_mut());
        }
    }

    #[test]
    fn half_a_surrogate_pair_at_the_start_of_a_window_is_dropped() {
        let mut window = units("😀 a");
        window.remove(0);
        assert_eq!(unsafe { text(window.as_ptr(), window.len()) }.as_deref(), Some(" a"));
        let lone = [0xD83Du16];
        assert_eq!(unsafe { text(lone.as_ptr(), 1) }, None);
        assert_eq!(unsafe { text(std::ptr::null(), 0) }, None);
    }
}

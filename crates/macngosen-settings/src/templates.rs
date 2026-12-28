//! The table of abbreviations with its templates (texts of several lines) as macOS stores it.
//!
//! Two lists: `MacroTable` holds what every release reads, `MacroTemplates` the rest, which 0.1.13
//! would drop when it saves the table. The table travels as one text: the lines of the first list,
//! then those of the second, each after a tab, which no abbreviation starts with. A line of the
//! second is its place in the table, the abbreviation and the text with its line breaks as `\n`.

use ngosen_settings::macros::{Pair, find, line_count, same_key};
use ngosen_settings::templates::{Draft, clean};
use ngosen_settings::words::count;
use wingosen_typing::{MAX_TEXT_CHARS, MAX_WORD_CHARS, join_table, parse_table, valid_abbreviation};

use crate::quote;

pub const LINES: &str = "MacroTable";
pub const APART: &str = "MacroTemplates";

/// Longest text a release before the templates keeps, in characters.
const OLD_MAX_TEXT: usize = 500;

fn apart(line: &Pair) -> bool {
    line.0.starts_with(['#', ';']) || line.1.contains('\n') || line.1.chars().count() > OLD_MAX_TEXT
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    let (mut out, mut chars) = (String::new(), text.chars());
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}

/// The whole table from the text it travels as.
pub fn read(table: &str) -> Vec<Pair> {
    let (mut lines, mut rest) = (Vec::new(), Vec::new());
    for line in table.split('\n').filter(|line| !line.is_empty()) {
        match line.strip_prefix('\t') {
            Some(entry) => rest.push(unescape(entry)),
            None => lines.push(line.to_owned()),
        }
    }
    let held = parse_table(&rest.iter().filter_map(|entry| Some(entry.split_once('\t')?.1)).collect::<Vec<_>>());
    if held.is_empty() {
        return parse_table(&lines);
    }
    // An earlier release does not show the templates, so the user may have given one's abbreviation
    // to another text there. Both stay in the list, the newer under a name of its own.
    let mut taken: Vec<Pair> = held.iter().cloned().chain(parse_table(&lines)).collect();
    for line in &mut lines {
        let Some((key, text)) = line.split_once('\t') else { continue };
        let Some(at) = find(&held, key) else { continue };
        if held[at].1 != text {
            let name = free_name(&taken, key);
            taken.push((name.clone(), String::new()));
            *line = format!("{name}\t{text}");
        }
    }
    parse_table(&join_table(lines, &rest))
}

/// An abbreviation like `key` that the table does not have: `stk2`, or `đcx` where a digit cannot
/// follow a Vietnamese letter.
fn free_name(table: &[Pair], key: &str) -> String {
    let stem: String = key.chars().take(MAX_WORD_CHARS - 4).collect();
    let digits = valid_abbreviation(&format!("{stem}2"));
    let names = (2..).map(|n: usize| if digits { format!("{stem}{n}") } else { stem.clone() + &letters(n - 2) });
    names.into_iter().find(|name| find(table, name).is_none()).unwrap_or_default()
}

/// x, y, z, xx, yx, …
fn letters(mut n: usize) -> String {
    let mut out = String::new();
    loop {
        out.push(['x', 'y', 'z'][n % 3]);
        if n < 3 {
            return out;
        }
        n = n / 3 - 1;
    }
}

/// The two lists as they are stored.
pub fn split(table: &[Pair]) -> (Vec<String>, Vec<String>) {
    let (mut lines, mut rest) = (Vec::new(), Vec::new());
    for (place, line) in table.iter().enumerate() {
        let (key, text) = line;
        if apart(line) { rest.push(format!("{place}\t{key}\t{}", escape(text))) } else { lines.push(format!("{key}\t{text}")) }
    }
    (lines, rest)
}

/// The text the table travels as.
pub fn write(table: &[Pair]) -> String {
    let (lines, rest) = split(table);
    lines.iter().map(|line| format!("{line}\n")).chain(rest.iter().map(|line| format!("\t{line}\n"))).collect()
}

/// The table as lines for the engine, line breaks as they are.
pub fn for_engine(table: &str) -> Vec<String> {
    read(table).into_iter().map(|(key, text)| format!("{key}\t{text}")).collect()
}

/// Whether the table has a text of several lines.
pub fn any(table: &str) -> bool {
    read(table).iter().any(|line| line.1.contains('\n'))
}

fn draft(table: &[Pair], opened: Option<&str>) -> Draft {
    opened.and_then(|key| find(table, key)).map_or_else(Draft::default, |at| Draft::of(&table[at]))
}

/// What the sheet shows for what is typed in it: `{usable, changed, problem, in_key, size}`. `opened`:
/// the abbreviation of the template open, None for a new one.
pub fn view(table: &str, opened: Option<&str>, key: &str, text: &str) -> String {
    let (table, key, text) = (read(table), key.trim(), clean(text));
    let draft = draft(&table, opened);
    let changed = draft.changed(key, &text);
    let problem = draft.problem(&table, key, &text);
    // Something still to be typed is no fault to point at.
    let told = problem.as_ref().filter(|p| !p.unfinished).map(|p| capital(p.text.trim_start_matches("Chưa lưu: ")));
    format!(
        "{{\"usable\":{},\"changed\":{changed},\"problem\":{},\"in_key\":{},\"size\":{}}}",
        changed && problem.is_none(),
        quote(&told.unwrap_or_default()),
        problem.is_some_and(|p| p.in_key),
        quote(&format!("{}/{} ký tự", count(text.chars().count()), count(MAX_TEXT_CHARS))),
    )
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// The table with the template in it, and what to say; None when it cannot be saved.
pub fn put(table: &str, opened: Option<&str>, key: &str, text: &str) -> Option<(String, String)> {
    let (table, key, text) = (read(table), key.trim(), clean(text));
    let draft = draft(&table, opened);
    if !draft.changed(key, &text) || draft.problem(&table, key, &text).is_some() {
        return None;
    }
    let (next, entry) = draft.put(&table, key, &text);
    Some((write(&next), format!("Đã lưu mẫu “{}”.", entry.0)))
}

/// One line of the list: `{key, text, line, lines}`, `line` being its first with something on it.
pub fn row(line: &Pair) -> String {
    let (key, text) = line;
    let first = ngosen_settings::macros::first_line(text);
    format!("{{\"key\":{},\"text\":{},\"line\":{},\"lines\":{}}}", quote(key), quote(text), quote(first), line_count(text))
}

/// Whether `key` is a template's, for what to say of its removal.
pub fn is_template(table: &[Pair], key: &str) -> bool {
    table.iter().any(|line| same_key(&line.0, key) && line.1.contains('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(all: &[(&str, &str)]) -> Vec<Pair> {
        all.iter().map(|(k, t)| (k.to_string(), t.to_string())).collect()
    }

    #[test]
    fn every_text_comes_back_as_it_was() {
        let long = "ơ".repeat(2000);
        let table = pairs(&[
            ("vn", "Việt Nam"),
            ("stk", "Ngân hàng\nSố\n\n0\\n1\\"),
            ("#dc", "Số 1"),
            ("dai", &long),
            ("hn", "Hà Nội \\n"),
            ("ab", "\n x \n"),
        ]);
        assert_eq!(read(&write(&table)), table);
        assert_eq!(for_engine(&write(&table))[1], "stk\tNgân hàng\nSố\n\n0\\n1\\");
    }

    #[test]
    fn an_earlier_release_finds_only_lines_it_can_keep() {
        let table = pairs(&[("vn", "Việt Nam"), ("stk", "a\nb"), ("#dc", "Số 1"), ("dai", &"a".repeat(501)), ("vua", &"a".repeat(500))]);
        let (lines, rest) = split(&table);
        assert_eq!(lines.iter().map(|l| l.split_once('\t').unwrap().0).collect::<Vec<_>>(), ["vn", "vua"]);
        assert_eq!(rest[0], "1\tstk\ta\\nb");
        assert!(rest.iter().all(|l| !l.contains('\n')));
    }

    #[test]
    fn a_table_without_templates_is_stored_as_before() {
        let plain = "vn\tViệt Nam\nhn\tHà Nội\n";
        assert_eq!(write(&read(plain)), plain);
        assert!(!any(plain) && any("\t0\tstk\ta\\nb\n"));
    }

    #[test]
    fn an_abbreviation_given_twice_across_releases_keeps_both_texts() {
        let stored = "stk\tsố tài khoản\nstk2\tkhác\nđc\tđịa chỉ\nvn\tViệt Nam\n\t0\tstk\ta\\nb\n\t1\tđc\tc\\nd\n";
        let table = read(stored);
        let want = [("stk", "a\nb"), ("đc", "c\nd"), ("stk3", "số tài khoản"), ("stk2", "khác"), ("đcx", "địa chỉ"), ("vn", "Việt Nam")];
        assert_eq!(table, pairs(&want));
        // Reading again what was written changes nothing more.
        assert_eq!(read(&write(&table)), table);
        // The same text twice is one.
        assert_eq!(read("#a\tx\n\t0\t#a\tx\n"), pairs(&[("#a", "x")]));
    }

    #[test]
    fn a_broken_line_takes_no_other_with_it() {
        assert_eq!(read("\tx\n\t\n\t1\n\t5\tstk\ta\\nb\nvn\tViệt Nam\nrubbish\n"), pairs(&[("vn", "Việt Nam"), ("stk", "a\nb")]));
    }

    const TABLE: &str = "vn\tViệt Nam\n\t1\tstk\ta\\nb\n";

    #[test]
    fn a_template_is_added_changed_and_renamed() {
        let (table, said) = put(TABLE, None, " bh ", "một\r\nhai").unwrap();
        assert_eq!(said, "Đã lưu mẫu “bh”.");
        assert_eq!(read(&table)[2], ("bh".to_owned(), "một\nhai".to_owned()));
        let (table, _) = put(&table, Some("stk"), "tk", "a\nc").unwrap();
        assert_eq!(read(&table), pairs(&[("vn", "Việt Nam"), ("tk", "a\nc"), ("bh", "một\nhai")]));
    }

    #[test]
    fn a_template_takes_no_other_abbreviation() {
        assert_eq!(put(TABLE, None, "VN", "a\nb"), None);
        assert_eq!(put(TABLE, Some("stk"), "vn", "a\nb"), None);
        let shown = view(TABLE, None, "vn", "a\nb");
        assert!(shown.contains("\"usable\":false") && shown.contains("\"in_key\":true"), "{shown}");
        assert!(shown.contains("\"problem\":\"Chữ tắt “vn” đã dùng cho một gõ tắt khác.\""), "{shown}");
        for (key, text) in [("", "a\nb"), ("bh", ""), ("bh", "\n\n"), ("a b", "x"), ("bh", &"a".repeat(2001))] {
            assert_eq!(put(TABLE, None, key, text), None, "{key}");
        }
    }

    #[test]
    fn the_sheet_points_at_no_fault_while_something_is_still_to_be_typed() {
        let shown = view(TABLE, None, "", "");
        assert!(shown.contains("\"usable\":false,\"changed\":false,\"problem\":\"\""), "{shown}");
        let shown = view(TABLE, None, "bh", "");
        assert!(shown.contains("\"changed\":true,\"problem\":\"\"") && shown.contains("0/2.000 ký tự"), "{shown}");
        assert!(view(TABLE, Some("stk"), "stk", "a\nb").contains("\"changed\":false"));
        assert!(view(TABLE, None, "bh", &"a".repeat(2001)).contains("Mẫu dài 2.001 ký tự, tối đa 2.000."));
    }
}

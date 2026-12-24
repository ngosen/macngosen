//! What the settings window on macOS shows and stores. The pages, their rows and their words are
//! the ones of the Windows window (`ngosen_settings::pages`), less what macOS does not act on yet,
//! so that the two do not drift apart. Nothing here needs macOS.

use std::collections::BTreeSet;

use ngosen_settings::pages::{self, Block, Side, State};
use ngosen_settings::{keys, words};

/// The settings macOS acts on so far. A setting of the table that is not here has no effect on
/// macOS yet, so the window does not show it.
pub const OFFERED: [&str; 9] = [
    "InputMethod",
    "ModernStyle",
    "AutoNonVnRestore",
    "W2U",
    "BracketTransform",
    "ShortFinals",
    "ShortOnsets",
    "DoubleSpaceToPeriod",
    "DoubleHyphenToEmDash",
];

/// The input methods offered, as the Windows window offers them: the table still lists the ones
/// it no longer does.
pub const METHODS: [&str; 3] = ["Telex", "VNI", "Telex + VNI"];

/// The pages of the Windows window that are drawn from its rows here: Gõ chữ, Gõ nhanh, Nâng cao.
const ROW_PAGES: [usize; 3] = [0, 1, 2];

/// What a stored value means: the default when it is not set or not one of the values. None for
/// a setting that is not offered. macOS has no installs from before the table, so nothing is read
/// as an older default.
pub fn meaning(name: &str, stored: Option<&str>) -> Option<&'static str> {
    if !OFFERED.contains(&name) {
        return None;
    }
    let spec = keys::spec(name)?;
    let read = spec.read(stored.map(str::trim), true);
    Some(if name == "InputMethod" && !METHODS.contains(&read) { spec.default } else { read })
}

/// The value of `name` in `stored`: on each line a name, a tab and the value.
fn find<'a>(stored: &'a str, name: &str) -> Option<&'a str> {
    stored.lines().filter_map(|l| l.split_once('\t')).find(|(n, _)| *n == name).map(|(_, v)| v)
}

/// The settings as the pages read them: the offered ones as stored, the others at their defaults.
fn state(stored: &str) -> State {
    let mut state = State::default();
    for spec in keys::ALL.iter() {
        state.values.insert(spec.name, meaning(spec.name, find(stored, spec.name)).unwrap_or(spec.default));
    }
    state
}

/// Help that names something of Windows or a setting macOS does not offer, said again for macOS.
fn help_here(name: &str, help: &str) -> String {
    match name {
        "AutoNonVnRestore" => "Chữ không phải tiếng Việt trả về đúng các phím đã gõ.".into(),
        // Where the text is read a step late or not at all, the pair stays as typed.
        "DoubleSpaceToPeriod" => format!("{help} Chưa chạy trong trình duyệt, VS Code và cửa sổ dòng lệnh."),
        "DoubleHyphenToEmDash" => "Chưa chạy trong trình duyệt, VS Code và cửa sổ dòng lệnh: ở đó -- giữ nguyên.".into(),
        _ => help.into(),
    }
}

/// One row with a control.
struct Row {
    name: &'static str,
    label: &'static str,
    help: String,
    example: String,
    toggle: bool,
    enabled: bool,
    value: &'static str,
    values: Vec<&'static str>,
    choices: Vec<String>,
}

enum Item {
    Row(Row),
    Note(String),
    Try(&'static str, &'static str),
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

/// The rows of page `page` that macOS acts on, under the headings they stand under.
fn sections(stored: &str, page: usize) -> Vec<Section> {
    let mut state = state(stored);
    // A group of the Windows page is a heading here: all of them are open.
    let groups: BTreeSet<_> = pages::page(&state, page, None)
        .iter()
        .filter_map(|b| if let Block::Group { id, .. } = b { Some(*id) } else { None })
        .collect();
    state.open = groups;
    let mut all = vec![Section { title: "", items: vec![] }];
    for block in pages::page(&state, page, None) {
        match block {
            Block::Heading(title) | Block::Group { label: title, .. } => all.push(Section { title, items: vec![] }),
            Block::Row { label, help, example, side, .. } => {
                let (name, toggle) = match side {
                    Side::Toggle(name) | Side::Both(_, _, name) => (name, true),
                    Side::Choice(name) => (name, false),
                    _ => continue,
                };
                if !OFFERED.contains(&name) {
                    continue;
                }
                let row = Row {
                    name,
                    label,
                    help: help_here(name, &help),
                    example,
                    toggle,
                    enabled: state.enabled(name),
                    value: state.value(name),
                    values: state.values_of(name),
                    choices: state.choices(name),
                };
                all.last_mut().unwrap().items.push(Item::Row(row));
            }
            Block::Try(label, help) => all.push(Section { title: label, items: vec![Item::Try(label, help)] }),
            // The one note about the settings offered; the others are about lists not here yet.
            Block::Note(text) if text.starts_with("Đang bớt khoảng") => {
                all.last_mut().unwrap().items.push(Item::Note(text));
            }
            _ => {}
        }
    }
    all.retain(|s| s.items.iter().any(|i| !matches!(i, Item::Note(_))));
    all
}

/// The pages with something on them, for the window: a list of `{title, sections}`; a section is
/// `{title, items}`; an item is `{kind: "toggle" | "choice", name, label, help, example, enabled,
/// value, values, choices}`, `{kind: "note", text}` or `{kind: "try", label, help}`.
pub fn pages_json(stored: &str) -> String {
    let list = |items: &[String]| items.join(",");
    let texts = |items: Vec<&str>| items.into_iter().map(quote).collect::<Vec<_>>().join(",");
    let item = |item: &Item| match item {
        Item::Row(r) => format!(
            "{{\"kind\":{},\"name\":{},\"label\":{},\"help\":{},\"example\":{},\"enabled\":{},\"value\":{},\"values\":[{}],\"choices\":[{}]}}",
            quote(if r.toggle { "toggle" } else { "choice" }),
            quote(r.name),
            quote(r.label),
            quote(&r.help),
            quote(&r.example),
            r.enabled,
            quote(r.value),
            texts(r.values.clone()),
            texts(r.choices.iter().map(String::as_str).collect())
        ),
        Item::Note(text) => format!("{{\"kind\":\"note\",\"text\":{}}}", quote(text)),
        Item::Try(label, help) => format!("{{\"kind\":\"try\",\"label\":{},\"help\":{}}}", quote(label), quote(help)),
    };
    let pages: Vec<String> = ROW_PAGES
        .iter()
        .filter_map(|&page| {
            let sections = sections(stored, page);
            if sections.is_empty() {
                return None;
            }
            let sections: Vec<String> = sections
                .iter()
                .map(|s| {
                    let items: Vec<String> = s.items.iter().map(item).collect();
                    format!("{{\"title\":{},\"items\":[{}]}}", quote(s.title), list(&items))
                })
                .collect();
            Some(format!("{{\"title\":{},\"sections\":[{}]}}", quote(words::PAGES[page]), list(&sections)))
        })
        .collect();
    format!("[{}]", list(&pages))
}

/// How each offered setting is stored: its name, a tab, and `number` or `text`, a line each.
pub fn kinds() -> String {
    OFFERED
        .iter()
        .filter_map(|name| keys::spec(name))
        .map(|s| format!("{}\t{}\n", s.name, if s.dword { "number" } else { "text" }))
        .collect()
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(stored: &str, page: usize) -> Vec<Row> {
        let items = sections(stored, page).into_iter().flat_map(|s| s.items);
        items.filter_map(|i| if let Item::Row(r) = i { Some(r) } else { None }).collect()
    }

    fn row(stored: &str, page: usize, name: &str) -> Row {
        rows(stored, page).into_iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no row for {name}"))
    }

    #[test]
    fn every_offered_setting_has_exactly_one_row() {
        let all: Vec<&str> = ROW_PAGES.iter().flat_map(|&p| rows("", p)).map(|r| r.name).collect();
        for name in OFFERED {
            assert_eq!(all.iter().filter(|n| **n == name).count(), 1, "{name}");
            assert!(keys::spec(name).is_some(), "{name} is not in the table");
        }
        assert_eq!(all.len(), OFFERED.len(), "a row for a setting not offered: {all:?}");
    }

    #[test]
    fn a_row_shows_what_is_stored() {
        let method = row("InputMethod\tvni\n", 0, "InputMethod");
        assert_eq!((method.label, method.value, method.toggle), ("Kiểu gõ", "VNI", false));
        assert_eq!(method.values, METHODS);
        assert_eq!(method.choices, METHODS);
        assert_eq!(method.example, "vie6t5 → việt");
        let tone = row("ModernStyle\t0\n", 2, "ModernStyle");
        assert_eq!((tone.label, tone.value), ("Cách bỏ dấu", "0"));
        assert_eq!(tone.choices, ["Kiểu mới: hoà, thuý", "Kiểu cũ: hòa, thúy"]);
        assert_eq!(tone.values, ["1", "0"]);
        let w = row("", 1, "W2U");
        assert_eq!((w.label, w.value, w.toggle), ("Gõ w ra ư", "non-start", false));
        assert_eq!(w.values.len(), w.choices.len());
        assert!(row("", 1, "ShortFinals").toggle);
    }

    #[test]
    fn a_stored_value_means_what_the_table_says() {
        assert_eq!(meaning("InputMethod", None), Some("Telex"));
        assert_eq!(meaning("InputMethod", Some("vni")), Some("VNI"));
        // Still in the table, no longer offered.
        assert_eq!(meaning("InputMethod", Some("VIQR")), Some("Telex"));
        assert_eq!(meaning("InputMethod", Some("nothing")), Some("Telex"));
        assert_eq!(meaning("ModernStyle", Some("0")), Some("0"));
        assert_eq!(meaning("ModernStyle", Some("7")), Some("1"));
        assert_eq!(meaning("W2U", Some("Everywhere")), Some("everywhere"));
        assert_eq!(meaning("FixTypos", Some("1")), None);
    }

    #[test]
    fn rows_stand_under_the_headings_of_the_windows_page() {
        let titles = |page| sections("", page).into_iter().map(|s| s.title).collect::<Vec<_>>();
        assert_eq!(titles(0), ["", "Gõ thử"]);
        assert_eq!(titles(1), ["Bớt phím"]);
        assert_eq!(titles(2), ["Sửa chữ", "Bảng mã và cách bỏ dấu", "Khác"]);
    }

    #[test]
    fn short_typing_is_off_where_the_input_method_has_none() {
        assert!(row("", 1, "ShortFinals").enabled);
        let both = row("InputMethod\tTelex + VNI\n", 1, "ShortFinals");
        assert_eq!(both.enabled, ngosen_settings::savings::has_short_typing("Telex + VNI"));
    }

    #[test]
    fn no_row_speaks_of_windows() {
        for page in ROW_PAGES {
            for r in rows("", page) {
                for word in ["Windows", "Start", "thanh tác vụ", "Đoán dấu", "Word"] {
                    assert!(!r.help.contains(word), "{}: {}", r.name, r.help);
                }
            }
        }
    }

    #[test]
    fn the_pages_are_json_the_window_can_read() {
        let json = pages_json("");
        assert!(json.starts_with("[{\"title\":\"Gõ chữ\",\"sections\":[{\"title\":\"\",\"items\":[{\"kind\":\"choice\",\"name\":\"InputMethod\""), "{json}");
        assert!(json.contains("{\"kind\":\"try\",\"label\":\"Gõ thử\""), "{json}");
        assert!(json.contains("\"title\":\"Gõ nhanh\"") && json.contains("\"title\":\"Nâng cao\""), "{json}");
        assert_eq!(quote("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
        assert_eq!(kinds().lines().next(), Some("InputMethod\ttext"));
        assert!(kinds().contains("ModernStyle\tnumber\n"));
    }
}

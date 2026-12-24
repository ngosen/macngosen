//! What the settings window on macOS shows and stores. The pages, their rows and their words are
//! the ones of the Windows window (`ngosen_settings::pages`), less what macOS does not act on yet,
//! so that the two do not drift apart. Nothing here needs macOS.

use std::collections::{BTreeMap, BTreeSet};

use ngosen_settings::pages::{self, Block, Side, State};
use ngosen_settings::backup::{self, Backup, Place};
use ngosen_settings::store::{Area, Registry, Value};
use ngosen_settings::{apps, chat, keys, words};
use wingosen_typing::{AppRule, app_rule, with_app_rule, without_app_rule};

/// The settings macOS acts on so far. A setting of the table that is not here has no effect on
/// macOS yet, so the window does not show it.
pub const OFFERED: [&str; 13] = [
    "InputMethod",
    "ModernStyle",
    "AutoNonVnRestore",
    "W2U",
    "BracketTransform",
    "ShortFinals",
    "ShortOnsets",
    "DoubleSpaceToPeriod",
    "DoubleHyphenToEmDash",
    // Used by the window's own page, not by typing.
    "ConvertFrom",
    "ConvertTo",
    "ConvertCase",
    "ConvertStripDiacritics",
];

/// The input methods offered, as the Windows window offers them: the table still lists the ones
/// it no longer does.
pub const METHODS: [&str; 3] = ["Telex", "VNI", "Telex + VNI"];

/// The pages of the Windows window that are drawn from its rows here: Gõ chữ, Gõ nhanh, Nâng cao,
/// Chuyển mã.
const ROW_PAGES: [usize; 4] = [0, 1, 2, pages::CONVERT];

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

/// `text` converted by the stored Convert settings, and the line under the result.
pub fn convert(stored: &str, text: &str) -> (String, String) {
    if text.is_empty() {
        return (String::new(), "Kết quả hiện ngay khi dán hoặc gõ.".into());
    }
    let number = |name| meaning(name, find(stored, name)).and_then(|v| v.parse().ok());
    let settings = wingosen_typing::convert_settings(
        meaning("ConvertFrom", find(stored, "ConvertFrom")),
        meaning("ConvertTo", find(stored, "ConvertTo")),
        number("ConvertCase"),
        number("ConvertStripDiacritics"),
    );
    if wingosen_typing::not_in_source(text, &settings) {
        // Read as the old charset, letters that are already Unicode would come out as others.
        return (text.to_owned(), format!("Đoạn này không phải chữ {}: để nguyên.", settings.from));
    }
    match wingosen_typing::convert(text, &settings) {
        Some(result) => (result, format!("{} ký tự.", words::count(words::letters(text)))),
        None => (String::new(), "Không chuyển được đoạn này.".into()),
    }
}

/// Everything stored, held in memory for the shared backup code. It travels as lines: `v`, name,
/// `number` or `text`, value; `l`, name, one item of a list; `k`, a chat abbreviation kept as
/// typed. No value holds a line break: the shared code takes none in a macro, a word or a rule.
struct Held {
    values: BTreeMap<(Area, String), Value>,
    kept: BTreeSet<String>,
}

/// The macro table has a key of its own on Windows and a name of its own here.
const MACROS: &str = "MacroTable";

impl Held {
    fn from(state: &str) -> Held {
        let mut values = BTreeMap::new();
        let mut lists: BTreeMap<(Area, String), Vec<String>> = BTreeMap::new();
        let mut kept = BTreeSet::new();
        let spot = |name: &str| if name == MACROS { (Area::Macros, "Table".to_string()) } else { (Area::Main, name.to_string()) };
        for line in state.lines() {
            let mut parts = line.splitn(3, '\t');
            match (parts.next(), parts.next(), parts.next()) {
                (Some("v"), Some(name), Some(rest)) => {
                    let value = match rest.split_once('\t') {
                        Some(("number", n)) => n.parse().ok().map(Value::dword),
                        Some(("text", t)) => Some(Value::text(t)),
                        _ => None,
                    };
                    values.extend(value.map(|v| (spot(name), v)));
                }
                (Some("l"), Some(name), Some(item)) => lists.entry(spot(name)).or_default().push(item.to_string()),
                (Some("k"), Some(key), None) => drop(kept.insert(key.to_lowercase())),
                _ => {}
            }
        }
        values.extend(lists.into_iter().map(|(spot, items)| (spot, Value::list(&items))));
        Held { values, kept }
    }

    fn state(&self) -> String {
        let mut out = String::new();
        for ((area, name), value) in &self.values {
            let name = if *area == Area::Macros { MACROS } else { name };
            if let Some(n) = value.as_dword() {
                out += &format!("v\t{name}\tnumber\t{n}\n");
            } else if let Some(text) = value.as_text() {
                out += &format!("v\t{name}\ttext\t{}\n", text);
            } else {
                for item in value.as_list().unwrap_or_default() {
                    out += &format!("l\t{name}\t{}\n", item);
                }
            }
        }
        self.kept.iter().for_each(|key| out += &format!("k\t{key}\n"));
        out
    }
}

impl Registry for Held {
    fn read(&self, area: Area, name: &str) -> std::io::Result<Option<Value>> {
        // macOS has no installs from before the newer defaults.
        if name == keys::SETTINGS_VERSION {
            return Ok(Some(Value::dword(1)));
        }
        Ok(self.values.get(&(area, name.to_string())).cloned())
    }
    fn write(&mut self, area: Area, name: &str, value: Option<&Value>) -> std::io::Result<()> {
        match value {
            Some(v) => drop(self.values.insert((area, name.to_string()), v.clone())),
            None => drop(self.values.remove(&(area, name.to_string()))),
        }
        Ok(())
    }
}

impl Place for Held {
    fn read_kept(&self) -> std::io::Result<BTreeSet<String>> {
        Ok(self.kept.clone())
    }
    fn write_kept(&mut self, key: &str, kept: bool) -> std::io::Result<()> {
        if kept { self.kept.insert(key.to_string()) } else { self.kept.remove(key) };
        Ok(())
    }
}

/// The backup file of everything in `state`. `made`: the local time, as 2026-12-20T09:05:07.
pub fn backup_text(state: &str, made: &str) -> Option<String> {
    let data = Backup::take(&Held::from(state), &chat::keys()).ok()?;
    Some(data.write(env!("CARGO_PKG_VERSION"), made))
}

/// What is stored once the backup file `bytes` is restored over `state`, and what to tell the
/// user; or why nothing changed. `name`: the file's name, for the message.
pub fn restore_text(state: &str, bytes: &[u8], name: &str) -> Result<(String, String), String> {
    let mut data = backup::read_file(bytes)?;
    if let Some(rules) = &mut data.apps {
        // A rule of a Windows program names no application here.
        let before = rules.len();
        rules.retain(|rule| !rule.exe.ends_with(".exe"));
        data.skipped += before - rules.len();
    }
    let mut held = Held::from(state);
    let steps = backup::restore(&mut held, &mut data, &chat::keys())
        .map_err(|_| "Không khôi phục được. Mọi thứ vẫn như trước.".to_string())?;
    let after = held.state();
    let from = if data.from_linux { " (tệp của bản Linux)" } else { "" };
    let mut said = if steps.is_empty() || after == Held::from(state).state() {
        format!("Cài đặt không phải đổi: đã giống “{name}”.")
    } else {
        format!("Đã khôi phục từ “{name}”{from}: {}.", data.summary())
    };
    if data.skipped > 0 {
        said += &format!(" Bỏ qua {} mục bản này không dùng được.", data.skipped);
    }
    if data.from_linux {
        said += " Chế độ từng app, emoji, cách gõ tự đặt và phím tắt của Linux không chuyển sang được.";
    }
    Ok((after, said))
}

/// How one application types.
pub struct ForApp {
    /// Its keys go through as typed.
    pub off: bool,
    /// The stored settings with what the application's rule changes.
    pub stored: String,
}

fn lines(text: &str) -> Vec<String> {
    text.lines().filter(|l| !l.is_empty()).map(String::from).collect()
}

fn text(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The settings for the application `bundle` (its bundle identifier, any case): `stored` as
/// [`meaning`] reads it, `rules` the rules of single apps, a line each as Ngó Sen on Windows keeps
/// them, with the bundle identifier where Windows has the program's file name.
pub fn for_app(stored: &str, rules: &str, bundle: &str) -> ForApp {
    let Some(rule) = app_rule(&lines(rules), bundle) else {
        return ForApp { off: false, stored: stored.to_owned() };
    };
    let mut all = stored.to_owned();
    // An input method that is not offered here follows the setting for all apps.
    if let Some(method) = rule.method.filter(|m| METHODS.contains(m)) {
        let others = stored.lines().filter(|l| l.split_once('\t').is_none_or(|(n, _)| n != "InputMethod"));
        all = others.map(|l| format!("{l}\n")).collect::<String>() + &format!("InputMethod\t{method}\n");
    }
    ForApp { off: rule.off, stored: all }
}

/// The rules with one thing changed for `bundle`: `off`, or `method` (empty: as all apps), None
/// leaving it as it is. `name` is what to call the app when it has no rule yet. A rule that says
/// nothing any more is taken away unless `keep_empty`: the window keeps an app just added.
pub fn rule_set(rules: &str, bundle: &str, name: &str, off: Option<bool>, method: Option<&str>, keep_empty: bool) -> String {
    let all = lines(rules);
    let Some(mut rule) = app_rule(&all, bundle).or_else(|| AppRule::read(bundle).map(|r| r.named(name))) else {
        return text(&all);
    };
    if let Some(off) = off {
        rule.off = off;
    }
    if let Some(method) = method {
        rule.method = METHODS.iter().copied().find(|m| *m == method);
    }
    if rule.is_empty() && !keep_empty {
        return text(&without_app_rule(&all, &rule.exe));
    }
    text(&with_app_rule(&all, &rule))
}

pub fn rule_removed(rules: &str, bundle: &str) -> String {
    text(&without_app_rule(&lines(rules), bundle))
}

/// The rules for the window: a list of `{app, name, off, method, summary}`; `method` is empty
/// when the app types as all do.
pub fn rules_json(rules: &str) -> String {
    let all: Vec<String> = apps::rules(&lines(rules))
        .iter()
        .map(|r| {
            format!(
                "{{\"app\":{},\"name\":{},\"off\":{},\"method\":{},\"summary\":{}}}",
                quote(&r.exe),
                quote(&r.name),
                r.off,
                quote(r.method.filter(|m| METHODS.contains(m)).unwrap_or("")),
                quote(&apps::summary(r))
            )
        })
        .collect();
    format!("[{}]", all.join(","))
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
    /// The field for the text to convert and the one for the result.
    Convert,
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
            // Two choices side by side on Windows: two rows here.
            Block::Swap(sides) => {
                for (name, label) in sides.into_iter().filter(|(name, _)| OFFERED.contains(name)) {
                    let row = Row {
                        name,
                        label,
                        help: String::new(),
                        example: String::new(),
                        toggle: false,
                        enabled: true,
                        value: state.value(name),
                        values: state.values_of(name),
                        choices: state.choices(name),
                    };
                    all.last_mut().unwrap().items.push(Item::Row(row));
                }
            }
            Block::Pair(..) => all.push(Section { title: "", items: vec![Item::Convert] }),
            Block::Try(label, help) => all.push(Section { title: label, items: vec![Item::Try(label, help)] }),
            // The one note about the settings offered; the others are about lists not here yet.
            Block::Note(text) if text.starts_with("Đang bớt khoảng") || text.starts_with("Chữ gõ bằng font") => {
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
        Item::Convert => "{\"kind\":\"convert\"}".to_string(),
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

    #[test]
    fn text_in_an_old_charset_becomes_unicode() {
        assert_eq!(convert("", "Céng hoµ x· héi"), ("Cộng hoà xã hội".to_string(), "15 ký tự.".to_string()));
        assert_eq!(convert("", ""), (String::new(), "Kết quả hiện ngay khi dán hoặc gõ.".to_string()));
        let plain = "ConvertFrom\tUnicode\nConvertStripDiacritics\t1\n";
        assert_eq!(convert(plain, "Tiếng Việt").0, "Tieng Viet");
        let upper = "ConvertFrom\tUnicode\nConvertCase\t1\n";
        assert_eq!(convert(upper, "Tiếng Việt").0, "TIẾNG VIỆT");
    }

    #[test]
    fn text_that_is_not_in_the_source_charset_is_left_alone() {
        // Read as TCVN3, "xã" would come out as "xó".
        let (result, status) = convert("", "Cộng hoà xã hội");
        assert_eq!(result, "Cộng hoà xã hội");
        assert!(status.contains("TCVN3 (ABC)"), "{status}");
    }

    #[test]
    fn the_convert_page_has_its_four_settings_and_the_two_fields() {
        let names: Vec<&str> = rows("", 4).iter().map(|r| r.name).collect();
        assert_eq!(names, ["ConvertFrom", "ConvertTo", "ConvertCase", "ConvertStripDiacritics"]);
        assert_eq!(row("", 4, "ConvertFrom").label, "Từ bảng mã");
        assert_eq!(row("", 4, "ConvertFrom").value, "TCVN3 (ABC)");
        let json = pages_json("");
        assert!(json.contains("{\"kind\":\"convert\"}"), "{json}");
        assert!(!json.contains("ConvertHotkey"), "{json}");
    }

    const STATE: &str = "v\tInputMethod\ttext\tVNI\nv\tShortOnsets\tnumber\t1\nl\tAppRules\tcom.apple.textedit\toff\t\t\tTextEdit\nl\tMacroTable\tvn\tViệt Nam\nl\tDictionaryWords\tđắk\n";

    #[test]
    fn a_backup_restores_into_an_empty_place() {
        let file = backup_text(STATE, "2026-12-24T14:30:00").unwrap();
        assert!(file.contains("\"windows\""), "{file}");
        let (state, summary) = restore_text("", file.as_bytes(), "a.json").unwrap();
        for line in STATE.lines() {
            assert!(state.lines().any(|l| l == line), "missing {line:?} in {state:?}");
        }
        assert!(summary.contains("1 gõ tắt") && summary.contains("cài đặt riêng của 1 app"), "{summary}");
    }

    #[test]
    fn a_restore_replaces_what_is_there() {
        let file = backup_text(STATE, "2026-12-24T14:30:00").unwrap();
        let now = "v\tInputMethod\ttext\tTelex\nv\tW2U\ttext\teverywhere\nl\tAppRules\ta.b\toff\t\t\tA\n";
        let (state, _) = restore_text(now, file.as_bytes(), "a.json").unwrap();
        assert!(state.contains("v\tInputMethod\ttext\tVNI\n"), "{state}");
        // Never changed when the backup was made: back to following the default.
        assert!(!state.contains("W2U"), "{state}");
        assert!(!state.contains("a.b"), "{state}");
    }

    #[test]
    fn what_is_not_a_backup_changes_nothing() {
        for bad in ["", "not json", "{}", "{\"windows\":3}"] {
            let why = restore_text(STATE, bad.as_bytes(), "a.json").unwrap_err();
            assert!(why.contains("Chưa đổi gì"), "{bad}: {why}");
        }
    }

    #[test]
    fn rules_of_windows_programs_are_not_restored() {
        let there = "l\tAppRules\tchrome.exe\toff\t\t\tChrome\nl\tAppRules\tcom.apple.textedit\toff\t\t\tTextEdit\n";
        let file = backup_text(there, "2026-12-24T14:30:00").unwrap();
        let (state, said) = restore_text("", file.as_bytes(), "a.json").unwrap();
        assert!(!state.contains("chrome.exe") && state.contains("com.apple.textedit"), "{state}");
        assert!(said.contains("Bỏ qua 1 mục"), "{said}");
    }

    #[test]
    fn a_kept_abbreviation_and_a_macro_come_back() {
        let there = "l\tMacroTable\tdc\tSố 1 Phố Huế\nk\tko\n";
        let file = backup_text(there, "2026-12-24T14:30:00").unwrap();
        let (state, _) = restore_text("", file.as_bytes(), "a.json").unwrap();
        assert!(state.contains("l\tMacroTable\tdc\tSố 1 Phố Huế\n"), "{state}");
        assert!(state.contains("k\tko\n"), "{state}");
        // The same file again changes nothing.
        let (again, said) = restore_text(&state, file.as_bytes(), "a.json").unwrap();
        assert_eq!(again, state);
        assert!(said.starts_with("Cài đặt không phải đổi"), "{said}");
    }

    const RULES: &str = "com.apple.TextEdit\toff\t\t\tTextEdit\n?\tnewer\ncom.google.chrome\t\tVNI\t\tChrome\n";

    #[test]
    fn an_app_without_a_rule_types_as_all_do() {
        let app = for_app("InputMethod\tVNI\n", RULES, "com.apple.Notes");
        assert_eq!((app.off, app.stored.as_str()), (false, "InputMethod\tVNI\n"));
        assert!(!for_app("", "", "com.apple.TextEdit").off);
        assert!(!for_app("", RULES, "").off);
    }

    #[test]
    fn a_rule_switches_an_app_off_or_gives_it_an_input_method() {
        assert!(for_app("", RULES, "com.apple.textedit").off);
        assert!(for_app("", RULES, "COM.APPLE.TEXTEDIT").off);
        let chrome = for_app("InputMethod\tTelex\nW2U\teverywhere\n", RULES, "com.google.Chrome");
        assert!(!chrome.off);
        assert_eq!(meaning("InputMethod", find(&chrome.stored, "InputMethod")), Some("VNI"));
        assert_eq!(find(&chrome.stored, "W2U"), Some("everywhere"));
    }

    #[test]
    fn a_rule_with_an_input_method_not_offered_follows_all_apps() {
        let app = for_app("InputMethod\tVNI\n", "a.b\t\tVIQR\t\tA\n", "a.b");
        assert_eq!(meaning("InputMethod", find(&app.stored, "InputMethod")), Some("VNI"));
    }

    #[test]
    fn switching_off_from_the_menu_adds_a_rule_and_switching_on_takes_it_away() {
        let off = rule_set("", "com.apple.TextEdit", "TextEdit", Some(true), None, false);
        assert_eq!(off, "com.apple.textedit\toff\t\t\tTextEdit\n");
        assert_eq!(rule_set(&off, "com.apple.TextEdit", "TextEdit", Some(false), None, false), "");
        // A rule that still says something stays.
        let on = rule_set(RULES, "com.google.Chrome", "Chrome", Some(true), None, false);
        let back = rule_set(&on, "com.google.Chrome", "Chrome", Some(false), None, false);
        assert!(back.contains("com.google.chrome\t\tVNI\t\tChrome"), "{back}");
        // What cannot be read is kept.
        assert!(back.contains("?\tnewer"), "{back}");
    }

    #[test]
    fn the_window_changes_one_thing_of_a_rule_and_keeps_an_empty_one() {
        let added = rule_set("", "com.apple.Notes", "Notes", None, None, true);
        assert_eq!(added, "com.apple.notes\t\t\t\tNotes\n");
        let vni = rule_set(&added, "com.apple.Notes", "", None, Some("VNI"), true);
        assert_eq!(vni, "com.apple.notes\t\tVNI\t\tNotes\n");
        let general = rule_set(&vni, "com.apple.Notes", "", Some(true), Some(""), true);
        assert_eq!(general, "com.apple.notes\toff\t\t\tNotes\n");
        assert_eq!(rule_removed(&general, "COM.APPLE.NOTES"), "");
    }

    #[test]
    fn the_rules_are_json_for_the_window() {
        // By name, as the Windows page lists them.
        let json = rules_json(RULES);
        assert!(json.starts_with("[{\"app\":\"com.google.chrome\",\"name\":\"Chrome\",\"off\":false,\"method\":\"VNI\",\"summary\":\"VNI\"}"), "{json}");
        assert!(json.contains("\"app\":\"com.apple.textedit\",\"name\":\"TextEdit\",\"off\":true,\"method\":\"\",\"summary\":\"Luôn tắt tiếng Việt\""), "{json}");
        assert_eq!(rules_json(""), "[]");
    }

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

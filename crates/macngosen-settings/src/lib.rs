//! What the settings window on macOS shows and stores. The pages, their rows and their words are
//! the ones of the Windows window (`ngosen_settings::pages`), less what macOS does not act on yet,
//! so that the two do not drift apart. Nothing here needs macOS.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub mod templates;
pub mod update;

use ngosen_settings::pages::{self, Block, Side, State};
use ngosen_settings::backup::{self, Backup, Place};
use ngosen_settings::json::Json;
use ngosen_settings::store::{self, Area, Registry, Value};
use ngosen_settings::macros;
use ngosen_settings::{apps, chat, keys, mine, words};
use wingosen_typing::{AppRule, app_rule, with_app_rule, without_app_rule};

/// The settings macOS acts on so far. A setting of the table that is not here has no effect on
/// macOS yet, so the window does not show it.
pub const OFFERED: [&str; 27] = [
    "InputMethod",
    "ModernStyle",
    "AutoNonVnRestore",
    "PreferEnglish",
    "W2U",
    "BracketTransform",
    "ShortFinals",
    "ShortOnsets",
    "DoubleSpaceToPeriod",
    "DoubleHyphenToEmDash",
    "Macros",
    "ChatShorthand",
    keys::CAPITALS,
    keys::LINE_START,
    "EnableDictionary",
    "FixMisspellings",
    "FixTypos",
    "GuessDiacritics",
    "LearnDiacritics",
    "KeepAfter",
    "LockWordKey",
    "OutputCharset",
    // Used by the window's own page, not by typing.
    "ConvertFrom",
    "ConvertTo",
    "ConvertCase",
    "ConvertStripDiacritics",
    "ConvertHotkey",
];

/// Followed without a row on these pages: the first two have none, as in the Windows window, and the
/// last is on the page about Ngó Sen, which the window draws itself.
const ROWLESS: [&str; 3] = ["CapitalizeMacros", "RawWordAfterSlash", "UpdateCheck"];

/// Settings of macOS alone, not in the shared table: each with its values, the default first.
const OWN: [(&str, &[&str]); 2] = [("Vietnamese", &["1", "0"]), ("SwitchKey", &["option+z", "option+shift", "off"])];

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
    if let Some((_, values)) = OWN.iter().find(|(own, _)| *own == name) {
        let stored = stored.map(str::trim);
        return values.iter().find(|v| Some(**v) == stored).or(values.first()).copied();
    }
    if !OFFERED.contains(&name) && !ROWLESS.contains(&name) {
        return None;
    }
    let spec = keys::spec(name)?;
    let read = spec.read(stored.map(str::trim), true);
    Some(if name == "InputMethod" && !METHODS.contains(&read) { spec.default } else { read })
}

/// What the setting `name` means among `stored`, lines of a name, a tab and the value. The two
/// capital switches were one before the second was stored, so each reads the other.
pub fn value(stored: &str, name: &str) -> Option<&'static str> {
    if [keys::CAPITALS, keys::LINE_START].contains(&name) {
        return store::try_get(&Held::from_lines(stored), name).ok();
    }
    meaning(name, find(stored, name).map(str::trim))
}

/// What to store so that `name` means `value` and no other setting changes: a line each of a name,
/// a tab and its value, or of a name alone to remove it. Empty for a value it does not have.
pub fn change(stored: &str, name: &str, value: &str) -> String {
    if ![keys::CAPITALS, keys::LINE_START].contains(&name) {
        return format!("{name}\t{value}\n");
    }
    let done = store::save(&mut Held::from_lines(stored), &[(name, value)]).unwrap_or_default();
    done.iter()
        .map(|c| match c.after.as_ref().and_then(Value::as_dword) {
            Some(n) => format!("{}\t{n}\n", c.name),
            None => format!("{}\n", c.name),
        })
        .collect()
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

/// What the stored settings ask of the word store: the values of GuessDiacritics, FixTypos,
/// LearnDiacritics and KeepAfter as the window reads them, so an unset one is its default.
pub fn guess_values(stored: &str) -> [u32; 4] {
    ["GuessDiacritics", "FixTypos", "LearnDiacritics", "KeepAfter"].map(|name| {
        keys::spec(name).and_then(|spec| spec.read(find(stored, name).map(str::trim), true).parse().ok()).unwrap_or(0)
    })
}

/// The files of the word store, for the calls of the window that open one of their own.
fn store_files(table: &Path, names: &Path, learned: &Path) -> Result<wingosen_typing::StoreFiles, String> {
    let read = |path: &Path| std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()));
    let table: wingosen_typing::SharedTable = std::sync::Arc::new(read(table)?);
    Ok(wingosen_typing::StoreFiles { table, extras: read(names)?, learned: learned.to_owned() })
}

/// The learned words the table lacks, for the window: `{line, count, words}`, `words` being
/// those `wanted` finds, however it is written.
pub fn learned_view(table: &Path, names: &Path, learned: &Path, wanted: &str) -> String {
    let read = store_files(table, names, learned).and_then(wingosen_typing::new_words);
    let (line, words) = match read {
        Err(_) => ("Chưa đọc được chữ đã học.".to_string(), Vec::new()),
        Ok(text) => {
            let words: Vec<String> = text.lines().filter_map(|l| l.split('\t').next()).map(str::to_owned).collect();
            let line = match words.len() {
                0 => "Chưa học chữ mới nào.".to_string(),
                n => format!("Đã học {} chữ mới.", words::count(n)),
            };
            (line, words)
        }
    };
    let wanted = mine::fold(wanted);
    let shown: Vec<String> = words.iter().filter(|w| wanted.is_empty() || mine::fold(w).contains(&wanted)).map(|w| quote(w)).collect();
    format!("{{\"line\":{},\"count\":{},\"words\":[{}]}}", quote(&line), words.len(), shown.join(","))
}

/// Forgets one learned word; what to say.
pub fn learned_forget(table: &Path, names: &Path, learned: &Path, word: &str) -> String {
    match store_files(table, names, learned).and_then(|files| wingosen_typing::forget_word(files, word)) {
        Ok(_) => format!("Đã quên “{word}”."),
        Err(_) => format!("Không quên được “{word}”: tệp đang bận hoặc không ghi được. Thử lại sau."),
    }
}

/// Forgets everything learned; what to say.
pub fn learned_forget_all(learned: &Path) -> String {
    match wingosen_typing::forget_all(learned) {
        Ok(()) => "Đã quên hết những gì Đoán dấu đã học.".to_string(),
        Err(_) => "Không quên hết được. Thử lại sau.".to_string(),
    }
}

/// Whether F9 with these modifiers is the key that converts the selection (`ConvertHotkey`:
/// Control with Shift, or Control with Option where Windows has Alt). Command is never part of it.
pub fn is_convert_key(stored: &str, shift: bool, option: bool, command: bool) -> bool {
    match wingosen_typing::convert_key(find(stored, "ConvertHotkey").map(str::trim)) {
        Some(wingosen_typing::ConvertKey::CtrlShiftF9) => shift && !option && !command,
        Some(wingosen_typing::ConvertKey::CtrlAltF9) => option && !shift && !command,
        None => false,
    }
}

/// Whether Z with these modifiers switches between Vietnamese and English; `other`: any but Option.
pub fn is_switch_key(stored: &str, option: bool, other: bool) -> bool {
    option && !other && meaning("SwitchKey", find(stored, "SwitchKey")) == Some("option+z")
}

/// The selection converted by the stored Convert settings, or `None` when there is nothing to
/// put in its place: no text, text that is not in the source charset, or text left as it was.
pub fn convert_selection(stored: &str, text: &str) -> Option<String> {
    let number = |name| meaning(name, find(stored, name)).and_then(|v| v.parse().ok());
    let settings = wingosen_typing::convert_settings(
        meaning("ConvertFrom", find(stored, "ConvertFrom")),
        meaning("ConvertTo", find(stored, "ConvertTo")),
        number("ConvertCase"),
        number("ConvertStripDiacritics"),
    );
    if text.is_empty() || wingosen_typing::not_in_source(text, &settings) {
        return None;
    }
    wingosen_typing::convert(text, &settings).filter(|result| result != text)
}

/// One line of the machine check: `fix` rows count as work to do, a `note` only says something.
struct Check {
    kind: &'static str,
    title: &'static str,
    detail: String,
    /// The same for the copied report, in English.
    report: String,
}

/// The facts the window gathers, a line each of name, a tab and value: `listed`, `table`,
/// `secure` (1 or 0), `accessibility` (1, 0, or empty when the input method has not said yet)
/// and `others` (the other typing tools running, by name, with commas).
fn checks(facts: &str) -> Vec<Check> {
    let fact = |name: &str| find(facts, name).map(str::trim).unwrap_or("");
    let mut all = Vec::new();
    let listed = fact("listed") == "1";
    all.push(Check {
        kind: if listed { "ok" } else { "fix" },
        title: "Ngó Sen trong danh sách bàn phím",
        detail: if listed {
            "Đã có trong Cài đặt hệ thống › Bàn phím › Nguồn nhập.".into()
        } else {
            "Chưa có: mở Cài đặt hệ thống › Bàn phím › Nguồn nhập, bấm +, chọn Tiếng Việt rồi Ngó Sen.".into()
        },
        report: format!("input source listed: {}", if listed { "yes" } else { "NO" }),
    });
    if fact("vietnamese") == "0" {
        all.push(Check {
            kind: "note",
            title: "Đang gõ tiếng Anh",
            detail: "Chữ ra đúng như phím bấm. Muốn gõ tiếng Việt thì bật lại ở trang Gõ chữ, hoặc bấm chữ E trên thanh menu.".into(),
            report: "typing: English".into(),
        });
    }
    let others = fact("others");
    all.push(Check {
        kind: if others.is_empty() { "ok" } else { "fix" },
        title: "Bộ gõ tiếng Việt khác",
        detail: if others.is_empty() {
            "Không có bộ gõ nào khác đang chạy.".into()
        } else {
            format!("{others} đang chạy cùng lúc: hai bộ gõ cùng sửa một chữ sẽ ra chữ sai. Thoát {others} khi dùng Ngó Sen.")
        },
        report: format!("other typing tools running: {}", if others.is_empty() { "none" } else { others }),
    });
    let table = fact("table") == "1";
    all.push(Check {
        kind: if table { "ok" } else { "fix" },
        title: "Bảng từ để sửa chữ và đoán dấu",
        detail: if table {
            "Có trong bản cài.".into()
        } else {
            "Thiếu trong bản cài: Sửa lỗi trượt phím và Đoán dấu không chạy. Cài lại Ngó Sen.".into()
        },
        report: format!("word table in the bundle: {}", if table { "yes" } else { "NO" }),
    });
    let (kind, detail) = match fact("accessibility") {
        "1" => ("ok", "Đã cấp: Ngó Sen gõ được dấu trong Warp, và không gạch chân chữ đang gõ trong VS Code và trình duyệt họ Chrome."),
        "0" => (
            "note",
            "Chưa cấp: vẫn gõ được tiếng Việt, nhưng chữ đang gõ có gạch chân trong Google Docs, VS Code, một số trình duyệt họ Chrome (như Vivaldi, Arc), Warp và một số terminal khác. Muốn hết gạch chân thì cấp quyền Trợ năng (Accessibility) cho Ngó Sen trong Cài đặt hệ thống.",
        ),
        _ => ("note", "Chưa biết: gõ thử một chữ bằng Ngó Sen rồi bấm Kiểm tra lại."),
    };
    all.push(Check {
        kind,
        title: "Quyền Trợ năng",
        detail: detail.into(),
        report: format!("accessibility: {}", match fact("accessibility") { "1" => "granted", "0" => "not granted", _ => "unknown" }),
    });
    let secure = fact("secure") == "1";
    all.push(Check {
        kind: if secure { "note" } else { "ok" },
        title: "Chế độ nhập mật khẩu của macOS",
        detail: if secure {
            "Một app đang giữ chế độ này: Ngó Sen không gõ dấu trong app đó. Thường hết khi rời ô mật khẩu; kéo dài thì thoát app đang giữ.".into()
        } else {
            "Không app nào đang giữ.".into()
        },
        report: format!("secure input held: {}", if secure { "yes" } else { "no" }),
    });
    all
}

/// The machine check for the window: `{title, help, checks: [{kind, title, detail}]}`.
pub fn checks_json(facts: &str) -> String {
    let all = checks(facts);
    let fixes = all.iter().filter(|c| c.kind == "fix").count();
    let (title, help) = match fixes {
        0 => ("Mọi thứ đã sẵn sàng".to_string(), "Ngó Sen có đủ những gì nó cần trên máy này."),
        n => (format!("Có {n} việc cần sửa"), "Làm theo hướng dẫn ở dòng bị lỗi, rồi bấm Kiểm tra lại."),
    };
    let rows: Vec<String> = all
        .iter()
        .map(|c| format!("{{\"kind\":{},\"title\":{},\"detail\":{}}}", quote(c.kind), quote(c.title), quote(&c.detail)))
        .collect();
    format!("{{\"title\":{},\"help\":{},\"checks\":[{}]}}", quote(&title), quote(help), rows.join(","))
}

/// What "Chép thông tin máy" copies: the versions the window names (`macos`, `version` among the
/// facts), the checks, and the settings by name. No typed text and nothing of the tables: of
/// abbreviations, own words and rules only how many there are (`macros`, `words`, `rules`).
pub fn machine_info(facts: &str, stored: &str) -> String {
    let fact = |name: &str| find(facts, name).map(str::trim).unwrap_or("?");
    let mut out = format!("Ngó Sen {} on macOS {}\n", fact("version"), fact("macos"));
    for check in checks(facts) {
        out += &format!("{}\n", check.report);
    }
    out += &format!("abbreviations: {}, own words: {}, app rules: {}\n", fact("macros"), fact("words"), fact("rules"));
    out += "settings:\n";
    for name in OFFERED.into_iter().chain(OWN.map(|(name, _)| name)) {
        if let Some(value) = value(stored, name) {
            // Not stored, yet not the default either: one stored switch for capitals covers both.
            let note = match find(stored, name) {
                Some(_) => "",
                None if meaning(name, None) == Some(value) => " (default)",
                None => " (not stored)",
            };
            out += &format!("  {name} = {value}{note}\n");
        }
    }
    out
}

/// Whether the stored settings switch the user's own words on.
pub fn words_on(stored: &str) -> bool {
    keys::spec("EnableDictionary").is_some_and(|spec| spec.read(find(stored, "EnableDictionary").map(str::trim), true) == "1")
}

/// The user's own words travel as lines, a word each, sorted.
fn mine_words(words: &str) -> Vec<String> {
    wingosen_typing::dictionary_words(&words.lines().map(str::to_owned).collect::<Vec<_>>())
}

fn mine_lines(words: &[String]) -> String {
    words.iter().map(|word| format!("{word}\n")).collect()
}

/// What the box over the user's words shows for what is typed in it:
/// `{usable, hint, count, words}`. `on`: whether the words are switched on.
pub fn mine_view(words: &str, typed: &str, on: bool) -> String {
    let words = mine_words(words);
    let (usable, hint) = match mine::candidate(typed, &words) {
        Ok(_) => (true, String::new()),
        Err(why) => (false, why),
    };
    let hint = if hint.is_empty() && !on && !words.is_empty() {
        "“Chữ của tôi” đang tắt nên những chữ bên dưới chưa có tác dụng.".to_string()
    } else {
        hint
    };
    let list: Vec<String> = words.iter().map(|word| quote(word)).collect();
    format!("{{\"usable\":{usable},\"hint\":{},\"count\":{},\"words\":[{}]}}", quote(&hint), words.len(), list.join(","))
}

/// The words with `typed` added in its place, and what to say; None when it cannot be added.
pub fn mine_put(words: &str, typed: &str) -> Option<(String, String)> {
    let words = mine_words(words);
    let word = mine::candidate(typed, &words).ok()?;
    Some((mine_lines(&mine::with(&words, &word)), format!("Đã thêm “{word}” vào Chữ của tôi.")))
}

/// The words without `word`, and what to say.
pub fn mine_without(words: &str, word: &str) -> (String, String) {
    let mut words = mine_words(words);
    words.retain(|w| w != word);
    (mine_lines(&words), format!("Đã xoá “{word}” khỏi Chữ của tôi."))
}

/// Whether the stored settings switch the chat abbreviations on.
pub fn chat_on(stored: &str) -> bool {
    keys::spec("ChatShorthand").is_some_and(|spec| spec.read(find(stored, "ChatShorthand").map(str::trim), true) == "1")
}

/// Every chat abbreviation, those kept as typed first: `[{key, text, kept}]`. `file`: where the
/// kept ones are counted, shared with the input method.
pub fn chat_json(file: &Path) -> String {
    let kept = chat::kept(file).unwrap_or_default();
    let rows: Vec<String> = chat::entries(&kept)
        .iter()
        .map(|(key, text)| format!("{{\"key\":{},\"text\":{},\"kept\":{}}}", quote(key), quote(text), kept.contains(&key.to_lowercase())))
        .collect();
    format!("[{}]", rows.join(","))
}

/// Keeps the abbreviation `key` as typed, or has it written out again. False when the file
/// could not be changed.
pub fn chat_keep(file: &Path, key: &str, keep: bool) -> bool {
    if keep { chat::keep_as_typed(file, key) } else { chat::expand_again(file, key) }.is_ok()
}

/// The abbreviations kept as typed, a line each.
pub fn chat_kept(file: &Path) -> String {
    chat::kept(file).unwrap_or_default().iter().map(|key| format!("{key}\n")).collect()
}

/// Makes the kept abbreviations exactly those of `keys` (a line each) that the table has.
pub fn chat_set_kept(file: &Path, keys: &str) -> bool {
    let Ok(now) = chat::kept(file) else { return false };
    let want: BTreeSet<String> = keys.lines().map(str::to_lowercase).collect();
    chat::keys().iter().map(|key| key.to_lowercase()).all(|key| match (now.contains(&key), want.contains(&key)) {
        (false, true) => chat::keep_as_typed(file, &key).is_ok(),
        (true, false) => chat::expand_again(file, &key).is_ok(),
        _ => true,
    })
}

/// Whether the stored settings switch abbreviations on, and whether their text takes the case
/// the abbreviation was typed in.
pub fn macros_on(stored: &str) -> (bool, bool) {
    let on = |name| keys::spec(name).is_some_and(|spec| spec.read(find(stored, name).map(str::trim), true) == "1");
    (on("Macros"), on("CapitalizeMacros"))
}

/// What the fields over the table show for what is typed in them, and the lines `wanted` finds:
/// `{button, usable, hint, template, count, rows}`. `editing`: the abbreviation being changed. `template`:
/// the one of several lines that the button opens instead, which one line must not replace.
pub fn macro_view(table: &str, editing: Option<&str>, key: &str, text: &str, wanted: &str) -> String {
    let table = templates::read(table);
    let edit = macros::edit(&table, editing, key, text);
    // Keys with digits or symbols are written over the text typed, so only where it is read as it is.
    const WHERE: &str = "không đổi trong thanh địa chỉ; trong cửa sổ dòng lệnh chỉ đổi khi gõ dấu cách";
    let template = macros::template(&table, editing, key.trim());
    let hint = if edit.usable && template.is_none() && wingosen_typing::symbol_key(key.trim()) {
        format!("Chữ tắt có số hoặc ký hiệu đổi khi gõ dấu cách hoặc Enter; {WHERE}.")
    } else {
        edit.hint
    };
    let rows: Vec<String> = macros::search(&table, wanted)
        .into_iter()
        .map(|i| templates::row(&table[i]))
        .collect();
    format!(
        "{{\"button\":{},\"usable\":{},\"hint\":{},\"template\":{},\"count\":{},\"rows\":[{}]}}",
        quote(edit.button),
        edit.usable,
        quote(&hint),
        template.map_or("null".into(), |i| quote(&table[i].0)),
        table.len(),
        rows.join(",")
    )
}

/// The table with the line added or changed, and what to say; None when the input method could
/// not use the line.
pub fn macro_put(table: &str, editing: Option<&str>, key: &str, text: &str) -> Option<(String, String)> {
    let table = templates::read(table);
    let (key, text) = (key.trim(), text.trim());
    let several = text.contains('\n') || macros::template(&table, editing, key).is_some();
    if several || !macros::edit(&table, editing, key, text).usable {
        return None;
    }
    let (next, said) = macros::put(&table, editing, key, text);
    Some((templates::write(&next), said))
}

/// The table without the abbreviation `key`, and what to say.
pub fn macro_without(table: &str, key: &str) -> (String, String) {
    let mut table = templates::read(table);
    let what = if templates::is_template(&table, key) { "mẫu" } else { "gõ tắt" };
    let named = macros::find(&table, key).map(|i| table.remove(i).0).unwrap_or_else(|| key.to_owned());
    (templates::write(&table), format!("Đã xoá {what} “{named}”."))
}

/// The table with the abbreviations of a file added (a table of Ngó Sen or of UniKey), and what to
/// say; or why nothing was read. An abbreviation the user has keeps the user's text.
pub fn macro_import(table: &str, bytes: &[u8], name: &str) -> Result<(String, String), String> {
    if bytes.len() as u64 > macros::MAX_IMPORT_BYTES {
        return Err(format!("Tệp “{name}” quá lớn để là bảng gõ tắt. Chưa đổi gì."));
    }
    let Some(text) = macros::decode(bytes) else {
        return Err(format!("Tệp “{name}” không phải Unicode. Trong UniKey, lưu lại bảng gõ tắt rồi thử lại. Chưa đổi gì."));
    };
    let file = macros::parse_file(&text);
    if file.found.is_empty() {
        return Err(for_mac(macros::nothing_in(name, &file)));
    }
    let merged = macros::merge(&templates::read(table), &file.found);
    let said = for_mac(macros::imported(name, &merged, &file.skipped, file.english));
    Ok((templates::write(&merged.table), said))
}

/// What the shared code says of a file, without the name of Windows.
fn for_mac(said: String) -> String {
    said.replace("trên Windows, gõ tắt", "trên Mac, gõ tắt")
}

/// The table as a file: the one UniKey reads, or a copy that keeps every line.
pub fn macro_file(table: &str, unikey: bool) -> String {
    let table = templates::read(table);
    if unikey { macros::unikey_file(&table) } else { macros::tabs_file(&table) }
}

/// Everything stored, held in memory for the shared backup code. It travels as lines: `v`, name,
/// `number` or `text`, value; `l`, name, one item of a list; `k`, a chat abbreviation kept as
/// typed. No line holds a line break: those of a template are written as in [`templates`].
struct Held {
    values: BTreeMap<(Area, String), Value>,
    kept: BTreeSet<String>,
}

impl Held {
    fn from(state: &str) -> Held {
        let mut values = BTreeMap::new();
        let mut lists: BTreeMap<(Area, String), Vec<String>> = BTreeMap::new();
        let mut kept = BTreeSet::new();
        // The macro table has a key of its own on Windows and names of its own here.
        let mut table = String::new();
        let spot = |name: &str| (Area::Main, name.to_string());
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
                (Some("l"), Some(templates::LINES), Some(item)) => table += &format!("{item}\n"),
                (Some("l"), Some(templates::APART), Some(item)) => table += &format!("\t{item}\n"),
                (Some("l"), Some(name), Some(item)) => lists.entry(spot(name)).or_default().push(item.to_string()),
                (Some("k"), Some(key), None) => drop(kept.insert(key.to_lowercase())),
                _ => {}
            }
        }
        values.extend(lists.into_iter().map(|(spot, items)| (spot, Value::list(&items))));
        let (lines, apart) = wingosen_typing::split_table(&templates::read(&table));
        for (name, part) in [(macros::NAME, lines), (macros::TEMPLATES, apart)] {
            if !part.is_empty() {
                values.insert((Area::Macros, name.to_string()), Value::list(&part));
            }
        }
        Held { values, kept }
    }

    /// The settings alone, from lines of a name, a tab and the value.
    fn from_lines(stored: &str) -> Held {
        let lines = stored.lines().filter_map(|l| l.split_once('\t'));
        let values = lines.map(|(name, text)| {
            let number = name == keys::OLD_LINE_START || keys::spec(name).is_some_and(|s| s.dword);
            let value = text.trim().parse().ok().filter(|_| number).map_or_else(|| Value::text(text), Value::dword);
            ((Area::Main, name.to_string()), value)
        });
        Held { values: values.collect(), kept: BTreeSet::new() }
    }

    fn state(&self) -> String {
        let mut out = String::new();
        let (lines, apart) = templates::split(&ngosen_settings::store::macro_table(self).unwrap_or_default());
        for (name, part) in [(templates::LINES, lines), (templates::APART, apart)] {
            part.iter().for_each(|item| out += &format!("l\t{name}\t{item}\n"));
        }
        for ((_, name), value) in self.values.iter().filter(|((area, _), _)| *area != Area::Macros) {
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

/// After the version in the "program" of a backup file: written on a Mac.
const MADE_HERE: &str = " (macOS)";

/// The backup file of everything in `state`. `made`: the local time, as 2026-12-20T09:05:07.
pub fn backup_text(state: &str, made: &str) -> Option<String> {
    let data = Backup::take(&Held::from(state), &chat::keys()).ok()?;
    Some(data.write(&format!("{}{MADE_HERE}", env!("CARGO_PKG_VERSION")), made))
}

fn made_on_a_mac(bytes: &[u8]) -> bool {
    let root = std::str::from_utf8(bytes).ok().and_then(Json::read);
    let program = root.as_ref().and_then(|r| r.get("meta")?.get("program")?.scalar());
    program.is_some_and(|p| p.ends_with(MADE_HERE))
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
        // An empty list clears what is stored: only a file from a Mac knows of no rules here.
        if rules.is_empty() && !made_on_a_mac(bytes) {
            data.apps = None;
        }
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
    if data.learned.is_some() {
        said += " Những chữ Ngó Sen đã học trong tệp chưa lấy sang được.";
    }
    if data.from_linux {
        said += " Chế độ từng app, emoji, cách gõ tự đặt và phím tắt của Linux không chuyển sang được.";
    }
    Ok((after, said))
}

/// Takes a restore back: `before` and `restored` are the states around it, `now` the state at the
/// undo. Returns the new state and what to tell the user. What was changed again since stays, as
/// with the shared `backup::undo`, whose steps would not outlive the call that restored.
pub fn undo_restore(before: &str, restored: &str, now: &str) -> (String, String) {
    let (before, restored, mut now) = (Held::from(before), Held::from(restored), Held::from(now));
    let mut left = 0;
    // These mean something only together.
    let capitals = [keys::CAPITALS, keys::LINE_START, keys::OLD_LINE_START].map(|name| (Area::Main, name.to_string()));
    let table = [macros::NAME, macros::TEMPLATES].map(|name| (Area::Macros, name.to_string()));
    let alone = |n: &&(Area, String)| !capitals.contains(n) && !table.contains(n);
    let names: BTreeSet<_> = before.values.keys().chain(restored.values.keys()).filter(alone).cloned().collect();
    for group in names.into_iter().map(|name| vec![name]).chain([capitals.to_vec(), table.to_vec()]) {
        if group.iter().all(|n| before.values.get(n) == restored.values.get(n)) {
            continue;
        }
        if group.iter().any(|n| now.values.get(n) != restored.values.get(n)) {
            left += 1;
            continue;
        }
        for name in group {
            match before.values.get(&name) {
                Some(value) => drop(now.values.insert(name, value.clone())),
                None => drop(now.values.remove(&name)),
            }
        }
    }
    for key in before.kept.symmetric_difference(&restored.kept) {
        if before.kept.contains(key) { now.kept.insert(key.clone()) } else { now.kept.remove(key) };
    }
    let kept = if left > 0 { format!(" Giữ {left} mục bạn đã đổi sau đó.") } else { String::new() };
    (now.state(), format!("Đã hoàn tác khôi phục.{kept}"))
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

/// Applications that show another computer: the keys belong to the input method over there, and
/// a word given its marks here would be typed twice over. The names follow XKey's
/// (github.com/xmannv/xkey, MIT); none was measured.
const REMOTE: [&str; 19] = [
    "com.apple.remotedesktop",
    "com.carriez.rustdesk",
    "com.citrix.receiver.nomas",
    "com.edovia.screens5",
    "com.microsoft.rdc.macos",
    "com.moonlight-stream.moonlight",
    "com.nomachine.nxplayer",
    "com.oray.sunloginc",
    "com.p5sys.jump.mac.viewer",
    "com.parallels.desktop.console",
    "com.parsecgaming.parsec",
    "com.philandro.anydesk",
    "com.realvnc.vncviewer",
    "com.splashtop.personal",
    "com.teamviewer.teamviewer",
    "com.vmware.fusion",
    "com.vmware.horizon",
    "com.youqu.todesk",
    "com.zuler.deskin",
];

/// Whether `bundle` is typed in without marks as long as it has no rule. Any rule of its own,
/// also one that says nothing, is the user's word and wins.
fn off_unless_ruled(bundle: &str) -> bool {
    REMOTE.iter().any(|name| name.eq_ignore_ascii_case(bundle))
}

/// The settings for the application `bundle` (its bundle identifier, any case): `stored` as
/// [`meaning`] reads it, `rules` the rules of single apps, a line each as Ngó Sen on Windows keeps
/// them, with the bundle identifier where Windows has the program's file name.
pub fn for_app(stored: &str, rules: &str, bundle: &str) -> ForApp {
    let Some(rule) = app_rule(&lines(rules), bundle) else {
        return ForApp { off: off_unless_ruled(bundle), stored: stored.to_owned() };
    };
    let mut all = stored.to_owned();
    // An input method that is not offered here follows the setting for all apps.
    if let Some(method) = rule.method.filter(|m| METHODS.contains(m)) {
        let others = stored.lines().filter(|l| l.split_once('\t').is_none_or(|(n, _)| n != "InputMethod"));
        all = others.map(|l| format!("{l}\n")).collect::<String>() + &format!("InputMethod\t{method}\n");
    }
    if let Some(charset) = rule.charset {
        let others = all.lines().filter(|l| l.split_once('\t').is_none_or(|(n, _)| n != "OutputCharset"));
        all = others.map(|l| format!("{l}\n")).collect::<String>() + &format!("OutputCharset\t{charset}\n");
    }
    ForApp { off: rule.off, stored: all }
}

/// The rules with the charset of `bundle` changed: one of the charsets' names, or empty for
/// the one all apps type in. As `rule_set` otherwise.
pub fn rule_charset(rules: &str, bundle: &str, name: &str, charset: &str, keep_empty: bool) -> String {
    let all = lines(rules);
    let Some(mut rule) = app_rule(&all, bundle).or_else(|| AppRule::read(bundle).map(|r| r.named(name))) else {
        return text(&all);
    };
    rule.charset = wingosen_typing::output_charset(charset).filter(|_| !charset.is_empty());
    if rule.is_empty() && !keep_empty && !off_unless_ruled(bundle) {
        return text(&without_app_rule(&all, &rule.exe));
    }
    text(&with_app_rule(&all, &rule))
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
    if rule.is_empty() && !keep_empty && !off_unless_ruled(bundle) {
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
                "{{\"app\":{},\"name\":{},\"off\":{},\"method\":{},\"charset\":{},\"summary\":{}}}",
                quote(&r.exe),
                quote(&r.name),
                r.off,
                quote(r.method.filter(|m| METHODS.contains(m)).unwrap_or("")),
                quote(r.charset.unwrap_or("")),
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
        state.values.insert(spec.name, value(stored, spec.name).unwrap_or(spec.default));
    }
    state
}

/// Help that names something of Windows or a setting macOS does not offer, said again for macOS.
fn help_here(name: &str, help: &str) -> String {
    match name {
        "AutoNonVnRestore" => "Chữ không phải tiếng Việt trả về đúng các phím đã gõ.".into(),
        // Where the text is read a step late or not at all, the pair stays as typed.
        "DoubleSpaceToPeriod" => format!("{help} Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh."),
        "DoubleHyphenToEmDash" => "Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh: ở đó -- giữ nguyên.".into(),
        // Written out only where Backspace can bring the abbreviation back: where the text is read as it is.
        "ChatShorthand" => "Bung theo danh sách có sẵn. Bung bằng dấu cách rồi xoá ngay thì ra lại chữ vừa gõ; chữ muốn luôn để nguyên thì chọn trong danh sách. Không bung trong thanh địa chỉ và cửa sổ dòng lệnh.".into(),
        // The Windows text names the Windows programs it does not run in.
        "FixMisspellings" | "FixTypos" | "GuessDiacritics" => {
            let own = help.split(" Chưa chạy trong ").next().unwrap_or(help);
            format!("{own} Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh.")
        }
        // The key reads and replaces the selection itself, with no clipboard: only where the
        // application lets an input method do that.
        "ConvertHotkey" => "Chọn chữ trong app rồi bấm phím này: Ngó Sen đổi đoạn đó theo bảng mã ở trên. ⌘Z trả lại chữ cũ. Chạy ở những ô cho bộ gõ đọc đoạn đang chọn; ở nơi khác phím không làm gì. Hàng phím F đang chỉnh nhạc, độ sáng thì giữ thêm fn.".into(),
        keys::CAPITALS => format!("{help} Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh."),
        // Where answers lag only the keys tell, and they do not say that a field is empty.
        keys::LINE_START => {
            format!("{help} Trong trình duyệt họ Chrome và VS Code chỉ sau phím Enter vừa bấm. Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh.")
        }
        _ => help.into(),
    }
}

/// Two names all editions changed after the pinned commit of ngosen/wingosen. Goes once a later one is
/// pinned.
const RENAMED: [(&str, &str); 2] =
    [("Sửa chữ gõ sai", "Sửa lỗi trượt phím"), ("Tự khôi phục từ gõ sai", "Giữ nguyên từ không phải tiếng Việt")];

fn renamed(label: &'static str) -> &'static str {
    RENAMED.iter().find(|(old, _)| *old == label).map_or(label, |(_, new)| new)
}

fn renamed_in(help: String) -> String {
    RENAMED.iter().fold(help, |help, (old, new)| help.replace(old, &format!("“{new}”")))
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
    /// The table of abbreviations, with the fields that add to it.
    Macros,
    /// The chat abbreviations, each with its switch to keep it as typed.
    Chat,
    /// The user's own words, with the box that adds one.
    Mine,
    /// The new words the word store learned, each with a button to forget it.
    Learned,
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

/// The rows that switch between Vietnamese and English, first on the first page.
fn switch_section(stored: &str) -> Section {
    let row = |name: &'static str, label, help: &str, choices: &[&str]| {
        let values = OWN.iter().find(|(own, _)| *own == name).map(|(_, values)| values.to_vec()).unwrap_or_default();
        Item::Row(Row {
            name,
            label,
            help: help.into(),
            example: String::new(),
            toggle: choices.is_empty(),
            enabled: true,
            value: meaning(name, find(stored, name)).unwrap_or(""),
            values,
            choices: choices.iter().map(|c| c.to_string()).collect(),
        })
    };
    let help = match meaning("SwitchKey", find(stored, "SwitchKey")) {
        Some("option+z") => "Ngó Sen giữ phím này cho mình: Option+Z không còn gõ ra Ω, và VS Code không nhận được để bật tắt tự xuống dòng.",
        Some("option+shift") => "Bấm Option và Shift cùng lúc rồi thả ra, không kèm phím nào khác.",
        _ => "Vẫn đổi được bằng cách bấm chữ V hoặc E trên thanh menu.",
    };
    Section {
        title: "",
        items: vec![
            row("Vietnamese", "Gõ tiếng Việt", "Tắt thì chữ ra đúng như phím bấm, ở mọi ứng dụng. Thanh menu hiện V khi gõ tiếng Việt, E khi gõ tiếng Anh.", &[]),
            row("SwitchKey", "Phím chuyển Anh/Việt", help, &["Option+Z", "Option+Shift", "Không dùng"]),
        ],
    }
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
                    label: renamed(label),
                    help: renamed_in(help_here(name, &help)),
                    example,
                    toggle,
                    enabled: state.enabled(name),
                    value: state.value(name),
                    values: state.values_of(name),
                    // The keys as a Mac keyboard names them.
                    choices: state.choices(name).into_iter().map(|c| c.replace("Ctrl+", "Control+").replace("Alt+", "Option+")).collect(),
                };
                all.last_mut().unwrap().items.push(Item::Row(row));
                if name == "ChatShorthand" {
                    all.last_mut().unwrap().items.push(Item::Chat);
                }
                if name == "EnableDictionary" {
                    all.last_mut().unwrap().items.push(Item::Mine);
                }
                if name == "LearnDiacritics" {
                    all.last_mut().unwrap().items.push(Item::Learned);
                }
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
            Block::Macro { .. } => all.last_mut().unwrap().items.push(Item::Macros),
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
    if page == ROW_PAGES[0] {
        all.insert(0, switch_section(stored));
    }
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
        Item::Macros => "{\"kind\":\"macros\"}".to_string(),
        Item::Chat => "{\"kind\":\"chat\"}".to_string(),
        Item::Mine => "{\"kind\":\"mine\"}".to_string(),
        Item::Learned => "{\"kind\":\"learned\"}".to_string(),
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
        .chain(&ROWLESS)
        .filter_map(|name| keys::spec(name))
        .map(|s| format!("{}\t{}\n", s.name, if s.dword { "number" } else { "text" }))
        // Read, never offered: the second capital switch of the first versions.
        .chain([format!("{}\tnumber\n", keys::OLD_LINE_START)])
        .chain(["Vietnamese\tnumber\n".to_string(), "SwitchKey\ttext\n".to_string()])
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
        assert_eq!(names, ["ConvertFrom", "ConvertTo", "ConvertCase", "ConvertStripDiacritics", "ConvertHotkey"]);
        assert_eq!(row("", 4, "ConvertHotkey").choices, ["Không dùng", "Control+Shift+F9", "Control+Option+F9"]);
        assert!(!row("", 4, "ConvertHotkey").help.contains("Ctrl+Z"));
        assert_eq!(row("", 4, "ConvertFrom").label, "Từ bảng mã");
        assert_eq!(row("", 4, "ConvertFrom").value, "TCVN3 (ABC)");
        let json = pages_json("");
        assert!(json.contains("{\"kind\":\"convert\"}"), "{json}");
    }

    #[test]
    fn the_convert_key_is_off_until_chosen_and_takes_exactly_its_modifiers() {
        assert!(!is_convert_key("", true, false, false));
        let shift = "ConvertHotkey\tctrl+shift+f9\n";
        assert!(is_convert_key(shift, true, false, false));
        assert!(!is_convert_key(shift, false, true, false) && !is_convert_key(shift, true, true, false));
        assert!(!is_convert_key(shift, true, false, true));
        let option = "ConvertHotkey\tctrl+alt+f9\n";
        assert!(is_convert_key(option, false, true, false) && !is_convert_key(option, true, false, false));
    }

    #[test]
    fn a_selection_is_replaced_only_when_converting_changes_it() {
        // The defaults: TCVN3 to Unicode.
        assert_eq!(convert_selection("", "Céng hoµ").as_deref(), Some("Cộng hoà"));
        // Already Unicode, and plain letters: nothing to put in their place.
        assert_eq!(convert_selection("", "Cộng hoà"), None);
        assert_eq!(convert_selection("", "abc"), None);
        assert_eq!(convert_selection("", ""), None);
        assert_eq!(convert_selection("ConvertFrom\tUnicode\nConvertTo\tTCVN3 (ABC)\n", "Cộng hoà").as_deref(), Some("Céng hoµ"));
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

    const HERE: &str = "l\tAppRules\tcom.apple.textedit\toff\t\t\tTextEdit\n";

    /// A backup file as Ngó Sen on Windows writes it, with `inside` next to its settings.
    fn windows_file(inside: &str) -> String {
        format!(r#"{{"meta":{{"app":"ngosen","edition":"windows","version":1,"program":"1.8.4"}},"windows":{{"settings":{{"InputMethod":"VNI"}},{inside}}}}}"#)
    }

    #[test]
    fn a_windows_file_leaves_the_rules_of_mac_applications() {
        let chrome = r#""apps":[{"exe":"chrome.exe","name":"Chrome","vietnamese":"off","inputMethod":null,"charset":null}]"#;
        for inside in [chrome, r#""apps":[]"#] {
            let (state, _) = restore_text(HERE, windows_file(inside).as_bytes(), "a.json").unwrap();
            assert!(state.contains(HERE) && state.contains("VNI"), "{inside}: {state}");
        }
    }

    #[test]
    fn a_mac_file_without_rules_clears_them() {
        let file = backup_text("", "2026-12-24T14:30:00").unwrap();
        let (state, _) = restore_text(HERE, file.as_bytes(), "a.json").unwrap();
        assert!(!state.contains("AppRules"), "{state}");
        // One written before the mark says nothing about where its empty list is from.
        let old = file.replace(MADE_HERE, "");
        assert_ne!(old, file);
        let (state, _) = restore_text(HERE, old.as_bytes(), "a.json").unwrap();
        assert!(state.contains(HERE), "{state}");
    }

    #[test]
    fn learned_words_in_a_file_are_said_to_stay_out() {
        let file = windows_file(r#""learned":"timsen-personal 1\n1\t3\tđược\n""#);
        let (_, said) = restore_text("", file.as_bytes(), "a.json").unwrap();
        assert!(said.contains("đã học"), "{said}");
        let (_, said) = restore_text("", windows_file(r#""apps":[]"#).as_bytes(), "a.json").unwrap();
        assert!(!said.contains("đã học"), "{said}");
    }

    const RESTORED: &str = "v\tInputMethod\ttext\tVNI\nv\tShortOnsets\tnumber\t1\nl\tMacroTable\thn\tHà Nội\n";
    const BEFORE: &str = "v\tInputMethod\ttext\tTelex\nl\tAppRules\ta.b\toff\t\t\tA\nk\tko\n";

    fn same(a: &str, b: &str) {
        let sorted = |s: &str| s.lines().map(String::from).collect::<BTreeSet<_>>();
        assert_eq!(sorted(a), sorted(b));
    }

    #[test]
    fn an_undone_restore_leaves_everything_as_before() {
        let (state, said) = undo_restore(BEFORE, RESTORED, RESTORED);
        same(&state, BEFORE);
        assert_eq!(said, "Đã hoàn tác khôi phục.");
    }

    #[test]
    fn undo_keeps_what_was_changed_since_the_restore() {
        // Another tone placement, not touched by the restore, and another abbreviation in the list it wrote.
        let now = RESTORED.replace("Hà Nội", "Hải Ngoại") + "v\tModernStyle\tnumber\t1\n";
        let (state, said) = undo_restore(BEFORE, RESTORED, &now);
        same(&state, &(BEFORE.to_owned() + "l\tMacroTable\thn\tHải Ngoại\nv\tModernStyle\tnumber\t1\n"));
        assert_eq!(said, "Đã hoàn tác khôi phục. Giữ 1 mục bạn đã đổi sau đó.");
    }

    #[test]
    fn undo_does_not_bring_back_a_list_taken_away_and_written_anew() {
        let now = RESTORED.to_owned() + "l\tAppRules\tc.d\toff\t\t\tC\n";
        let (state, said) = undo_restore(BEFORE, RESTORED, &now);
        assert!(state.contains("c.d") && !state.contains("a.b"), "{state}");
        assert!(said.contains("Giữ 1 mục"), "{said}");
    }

    #[test]
    fn undo_treats_the_two_settings_of_capitals_as_one() {
        let line = |name: &str, n| format!("v\t{name}\tnumber\t{n}\n");
        let now = line(keys::CAPITALS, 0);
        let (state, _) = undo_restore(&line(keys::OLD_LINE_START, 1), &line(keys::CAPITALS, 1), &now);
        same(&state, &now);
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

    /// What a table may hold: a line, several lines, a long one and an abbreviation that starts with `#`.
    fn mixed() -> [(String, String); 5] {
        [("hn", "Ha Noi".into()), ("sg", "Sài Gòn".into()), ("mau", "một\nhai".into()), ("dai", "a".repeat(501)), ("#dc", "Số 1".into())]
            .map(|(k, t): (&str, String)| (k.to_owned(), t))
    }

    fn windows_macros(pairs: &[(String, String)]) -> String {
        let list: Vec<_> = pairs.iter().map(|(k, t)| format!("{{\"key\":{},\"text\":{}}}", quote(k), quote(t))).collect();
        windows_file(&format!("\"macros\":[{}]", list.join(",")))
    }

    fn entries(state: &str) -> Vec<(String, String)> {
        ngosen_settings::store::macro_table(&Held::from(state)).unwrap()
    }

    const MINE: &str = "l\tMacroTable\tvn\tViệt Nam\nl\tMacroTable\thn\tHà Nội\n";

    #[test]
    fn a_restore_replaces_the_table_templates_included() {
        let (state, said) = restore_text(MINE, windows_macros(&mixed()).as_bytes(), "a.json").unwrap();
        assert_eq!(entries(&state), mixed());
        assert!(state.contains("l\tMacroTemplates\t2\tmau\tmột\\nhai\n") && !state.contains("l\tMacroTable\tmau"), "{state}");
        assert!(said.contains("5 gõ tắt"), "{said}");
        // From here to a file and back.
        let file = backup_text(&state, "2026-12-28T14:30:00").unwrap();
        assert_eq!(entries(&restore_text("", file.as_bytes(), "b.json").unwrap().0), mixed());
        let (state, _) = restore_text(&state, windows_macros(&[]).as_bytes(), "a.json").unwrap();
        assert_eq!(entries(&state), []);
    }

    #[test]
    fn undo_puts_the_templates_back_with_the_table() {
        let mine = MINE.to_owned() + "l\tMacroTemplates\t0\tstk\ta\\nb\n";
        let (restored, _) = restore_text(&mine, windows_macros(&mixed()[..2]).as_bytes(), "a.json").unwrap();
        let (state, said) = undo_restore(&mine, &restored, &restored);
        assert_eq!(entries(&state), entries(&mine));
        assert_eq!(said, "Đã hoàn tác khôi phục.");
        // A template written since the restore: the whole table is left, not half of it put back.
        let now = restored.clone() + "l\tMacroTemplates\t2\tbh\tc\\nd\n";
        let (state, said) = undo_restore(&mine, &restored, &now);
        assert_eq!(entries(&state), entries(&now));
        assert!(said.contains("Giữ 1 mục"), "{said}");
    }

    #[test]
    fn an_import_takes_every_line_of_a_file() {
        // EVKey writes a line break as U+FFFE.
        let evkey = "\u{4}<<evkey\r\nmau||một\u{fffe}hai\r\n";
        let (table, said) = macro_import(TABLE, evkey.as_bytes(), "e.txt").unwrap();
        assert_eq!(table, format!("{TABLE}\t2\tmau\tmột\\nhai\n"));
        assert_eq!(said, "Đã thêm 1 gõ tắt từ “e.txt”.");
        // A copy with every line, read again.
        let all = templates::write(&mixed());
        assert_eq!(macro_import("", macro_file(&all, false).as_bytes(), "t.txt").unwrap().0, all);
        // A file with nothing in it, and one for typing English.
        assert!(macro_import(TABLE, b"abc\n", "x.txt").unwrap_err().contains("Không thấy gõ tắt nào"));
        let english = macro_import(TABLE, b";ngosen english who\nwho:World Health Organization\n", "l.txt").unwrap_err();
        assert!(english.contains("trên Mac") && !english.contains("Windows"), "{english}");
    }

    #[test]
    fn the_two_fields_never_replace_a_template() {
        let table = "vn\tViệt Nam\n\t1\tstk\ta\\nb\n";
        for (editing, key) in [(None, "STK"), (Some("stk"), "tk")] {
            assert_eq!(macro_put(table, editing, key, "x"), None);
            let view = macro_view(table, editing, key, "x", "");
            assert!(view.contains("\"template\":\"stk\"") && view.contains("Sửa mẫu…"), "{view}");
        }
        let view = macro_view(table, None, "", "", "");
        assert!(view.contains("\"template\":null") && view.contains("\"line\":\"a\",\"lines\":2"), "{view}");
        assert_eq!(macro_put(table, None, "ab", "a\nb"), None);
        assert_eq!(macro_without(table, "stk"), ("vn\tViệt Nam\n".into(), "Đã xoá mẫu “stk”.".into()));
    }

    #[test]
    fn the_fields_take_a_long_line_and_any_key_the_engine_takes() {
        assert_eq!(macro_put("", None, "#dc", "x").unwrap().0, "\t0\t#dc\tx\n");
        assert!(macro_put(TABLE, None, "dai", &"a".repeat(2000)).is_some());
        assert_eq!(macro_put(TABLE, None, "dai", &"a".repeat(2001)), None);
    }

    const TABLE: &str = "vn\tViệt Nam\nhn\tHà Nội\n";

    #[test]
    fn the_quick_page_has_the_abbreviations_under_their_switch() {
        assert_eq!(row("", 1, "Macros").label, "Dùng gõ tắt");
        assert_eq!(row("", 1, "Macros").value, "1");
        let json = pages_json("");
        let (switch, list) = (json.find("\"Macros\"").unwrap(), json.find("{\"kind\":\"macros\"}").unwrap());
        assert!(switch < list, "{json}");
    }

    #[test]
    fn an_abbreviation_is_added_changed_and_removed() {
        let (table, said) = macro_put("", None, "vn", "Việt Nam").unwrap();
        assert_eq!((table.as_str(), said.as_str()), ("vn\tViệt Nam\n", "Đã thêm gõ tắt “vn”."));
        let (table, said) = macro_put(&table, None, "VN", "Việt Nam ta").unwrap();
        assert_eq!((table.as_str(), said.as_str()), ("VN\tViệt Nam ta\n", "Đã thay gõ tắt “VN”."));
        let (table, _) = macro_put(&table, Some("VN"), "vnam", "Việt Nam").unwrap();
        assert_eq!(table, "vnam\tViệt Nam\n");
        assert_eq!(macro_without(TABLE, "HN"), ("vn\tViệt Nam\n".to_string(), "Đã xoá gõ tắt “hn”.".to_string()));
        // Nothing the input method could not type.
        assert_eq!(macro_put(TABLE, None, "a b", "x"), None);
        assert_eq!(macro_put(TABLE, None, "ab", ""), None);
    }

    #[test]
    fn the_fields_say_what_their_button_will_do() {
        let view = macro_view(TABLE, None, "vn", "x", "");
        assert!(view.contains("\"button\":\"Thay\"") && view.contains("\"usable\":true"), "{view}");
        assert!(view.contains("\"count\":2"), "{view}");
        let view = macro_view(TABLE, None, "a b", "x", "");
        assert!(view.contains("\"usable\":false"), "{view}");
        // A search shows the lines that hold it, in the key or in the text.
        let view = macro_view(TABLE, None, "", "", "nội");
        assert!(view.contains("\"rows\":[{\"key\":\"hn\",\"text\":\"Hà Nội\",\"line\":\"Hà Nội\",\"lines\":1}]"), "{view}");
    }

    #[test]
    fn a_key_with_a_digit_or_a_symbol_says_where_it_is_not_replaced() {
        let view = macro_view(TABLE, None, "h2o", "nước", "");
        assert!(view.contains("đổi khi gõ dấu cách hoặc Enter; không đổi trong thanh địa chỉ; trong cửa sổ dòng lệnh chỉ đổi khi gõ dấu cách"), "{view}");
        assert!(!view.contains("Excel"), "{view}");
    }

    #[test]
    fn a_file_of_unikey_is_taken_in_and_written_out() {
        let file = macro_file(TABLE, true);
        assert!(file.contains("vn:Việt Nam\r\n"), "{file}");
        let (table, said) = macro_import("vn\tViệt Nam\n", file.as_bytes(), "ukmacro.txt").unwrap();
        assert_eq!(table, TABLE);
        assert_eq!(said, "Đã thêm 1 gõ tắt từ “ukmacro.txt”.");
        assert_eq!(macro_file(TABLE, false), "vn\tViệt Nam\r\nhn\tHà Nội\r\n");
        // Not Unicode: nothing is read.
        assert!(macro_import(TABLE, &[0xff, 0xfe, 0xff], "x.txt").is_err());
    }

    fn kept_file(name: &str) -> std::path::PathBuf {
        let file = std::env::temp_dir().join(format!("macngosen-{}-{name}.tsv", std::process::id()));
        let _ = std::fs::remove_file(&file);
        file
    }

    #[test]
    fn the_quick_page_has_the_chat_abbreviations_with_their_list() {
        assert_eq!(row("", 1, "ChatShorthand").value, "0");
        assert!(row("", 1, "ChatShorthand").help.contains("Không bung trong thanh địa chỉ"), "{}", row("", 1, "ChatShorthand").help);
        let json = pages_json("");
        let (switch, list) = (json.find("\"ChatShorthand\"").unwrap(), json.find("{\"kind\":\"chat\"}").unwrap());
        assert!(switch < list, "{json}");
        assert_eq!(chat_on("ChatShorthand\t1\n"), true);
        assert_eq!(chat_on(""), false);
    }

    #[test]
    fn an_abbreviation_is_kept_as_typed_and_expanded_again() {
        let file = kept_file("keep");
        assert!(chat_json(&file).contains("{\"key\":\"ko\",\"text\":\"không\",\"kept\":false}"));
        assert!(chat_keep(&file, "ko", true));
        let json = chat_json(&file);
        // Those kept come first.
        assert!(json.starts_with("[{\"key\":\"ko\",\"text\":\"không\",\"kept\":true}"), "{json}");
        assert_eq!(chat_kept(&file), "ko\n");
        assert!(chat_keep(&file, "ko", false));
        assert_eq!(chat_kept(&file), "");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_restore_sets_which_abbreviations_are_kept() {
        let file = kept_file("restore");
        assert!(chat_keep(&file, "ko", true));
        assert!(chat_set_kept(&file, "dc\nnot-one\n"));
        assert_eq!(chat_kept(&file), "dc\n");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn two_capital_switches_that_were_one() {
        let both = |stored: &str| [row(stored, 1, keys::CAPITALS).value, row(stored, 1, keys::LINE_START).value];
        let apply = |stored: &str, change: &str| {
            let mut all: BTreeMap<&str, &str> = stored.lines().filter_map(|l| l.split_once('\t')).collect();
            change.lines().for_each(|l| match l.split_once('\t') {
                Some((name, value)) => drop(all.insert(name, value)),
                None => drop(all.remove(l)),
            });
            all.iter().map(|(n, v)| format!("{n}\t{v}\n")).collect::<String>()
        };
        assert_eq!(both(""), ["0", "0"]);
        for old in ["AutoCapitalizeAfterPunctuation\t1\n", "CapitalizeStartOfText\t1\n"] {
            assert_eq!(both(old), ["1", "1"], "{old}");
            assert_eq!(both(&apply(old, &change(old, keys::CAPITALS, "0"))), ["0", "1"], "{old}");
            assert_eq!(both(&apply(old, &change(old, keys::LINE_START, "0"))), ["1", "0"], "{old}");
        }
        assert_eq!(both(&apply("", &change("", keys::LINE_START, "1"))), ["0", "1"]);
        assert_eq!(both(&apply("", &change("", keys::CAPITALS, "1"))), ["1", "0"]);
        assert_eq!(change("", keys::CAPITALS, "7"), "");
        assert_eq!(change("", "ModernStyle", "1"), "ModernStyle\t1\n");
        assert!(kinds().contains("CapitalizeStartOfText\tnumber\n") && kinds().contains("CapitalizeLineStart\tnumber\n"));
    }

    #[test]
    fn english_first_is_offered_where_a_letter_types_a_mark() {
        assert_eq!(row("", 2, "PreferEnglish").value, "0");
        for (stored, on) in [("", true), ("InputMethod\tTelex + VNI\n", true), ("InputMethod\tVNI\n", false), ("AutoNonVnRestore\t0\n", false)] {
            assert_eq!(row(stored, 2, "PreferEnglish").enabled, on, "{stored}");
        }
    }

    #[test]
    fn the_quick_page_has_the_capitals() {
        let capital = row("", 1, "AutoCapitalizeAfterPunctuation");
        assert_eq!(capital.value, "0");
        assert!(capital.help.contains("Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh"), "{}", capital.help);
    }

    #[test]
    fn the_advanced_page_has_the_users_words_under_their_switch() {
        assert_eq!(row("", 2, "EnableDictionary").label, "Dùng Chữ của tôi");
        assert_eq!(row("", 2, "EnableDictionary").value, "0");
        let json = pages_json("");
        let (switch, list) = (json.find("\"EnableDictionary\"").unwrap(), json.find("{\"kind\":\"mine\"}").unwrap());
        assert!(switch < list, "{json}");
        assert!(words_on("EnableDictionary\t1\n") && !words_on(""));
    }

    #[test]
    fn a_word_is_added_in_its_place_and_removed() {
        let (words, said) = mine_put("pắk\n", " Búc ").unwrap();
        assert_eq!((words.as_str(), said.as_str()), ("búc\npắk\n", "Đã thêm “búc” vào Chữ của tôi."));
        assert_eq!(mine_put(&words, "búc"), None);
        assert_eq!(mine_put(&words, "hai chữ"), None);
        assert_eq!(mine_without(&words, "búc"), ("pắk\n".to_string(), "Đã xoá “búc” khỏi Chữ của tôi.".to_string()));
    }

    #[test]
    fn the_box_says_why_a_word_cannot_be_added() {
        let view = mine_view("pắk\n", "pắk", true);
        assert!(view.contains("\"usable\":false") && view.contains("đã có trong danh sách"), "{view}");
        let view = mine_view("pắk\n", "búc", true);
        assert!(view.contains("\"usable\":true") && view.contains("\"words\":[\"pắk\"]"), "{view}");
        // Switched off, the words wait.
        let view = mine_view("pắk\n", "", false);
        assert!(view.contains("đang tắt"), "{view}");
    }

    #[test]
    fn mixed_up_marks_are_put_right_unless_switched_off() {
        assert_eq!(row("", 2, "FixMisspellings").value, "1");
        assert_eq!(row("FixMisspellings\t0\n", 2, "FixMisspellings").value, "0");
        assert!(row("", 2, "FixMisspellings").help.ends_with("Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh."));
        assert!(kinds().contains("FixMisspellings\tnumber\n"));
    }

    #[test]
    fn the_word_store_has_its_rows_and_values() {
        assert_eq!(row("", 0, "FixTypos").value, "0");
        assert!(row("", 0, "FixTypos").help.contains("Không chạy trong thanh địa chỉ và cửa sổ dòng lệnh"));
        // Learning has nothing to learn from until one of the two is on.
        assert!(!row("", 0, "LearnDiacritics").enabled);
        assert!(row("FixTypos\t1\n", 0, "LearnDiacritics").enabled);
        assert_eq!(row("", 2, "GuessDiacritics").value, "0");
        assert_eq!(guess_values(""), [0, 0, 1, 2]);
        assert_eq!(guess_values("GuessDiacritics\t1\nFixTypos\t1\nLearnDiacritics\t0\nKeepAfter\t3\n"), [1, 1, 0, 3]);
    }

    #[test]
    fn a_rule_gives_an_app_a_charset_of_its_own() {
        let rules = rule_charset("", "com.example.Old", "Old", "TCVN3 (ABC)", false);
        assert!(rules_json(&rules).contains("\"charset\":\"TCVN3 (ABC)\""), "{rules}");
        let there = for_app("InputMethod\tVNI\nOutputCharset\tUnicode\n", &rules, "com.example.Old");
        assert_eq!(there.stored, "InputMethod\tVNI\nOutputCharset\tTCVN3 (ABC)\n");
        // Other apps type as all do.
        assert_eq!(for_app("InputMethod\tVNI\n", &rules, "com.example.New").stored, "InputMethod\tVNI\n");
        // Empty: as all apps, and a rule that says nothing goes.
        assert_eq!(rule_charset(&rules, "com.example.Old", "Old", "", false), "");
        // A name that is no charset changes nothing to one.
        assert_eq!(rule_charset("", "com.example.Old", "Old", "VISCII", false), "");
    }

    const GOOD: &str = "listed\t1\ntable\t1\naccessibility\t1\nsecure\t0\nothers\t\n";

    #[test]
    fn a_machine_with_all_it_needs_says_so() {
        let json = checks_json(GOOD);
        assert!(json.starts_with("{\"title\":\"Mọi thứ đã sẵn sàng\""), "{json}");
        assert!(!json.contains("\"kind\":\"fix\"") && !json.contains("\"kind\":\"note\""), "{json}");
        assert_eq!(json.matches("\"kind\":\"ok\"").count(), 5);
    }

    #[test]
    fn what_is_wrong_is_counted_and_what_is_only_worth_knowing_is_not() {
        // Another typing tool and no keyboard entry are faults; no permission and a held
        // password mode are notes.
        let json = checks_json("listed\t0\ntable\t1\naccessibility\t0\nsecure\t1\nothers\tOpenKey, EVKey\n");
        assert!(json.starts_with("{\"title\":\"Có 2 việc cần sửa\""), "{json}");
        assert!(json.contains("OpenKey, EVKey đang chạy cùng lúc"), "{json}");
        assert_eq!(json.matches("\"kind\":\"note\"").count(), 2);
        // Nothing said yet about the permission is not "not granted".
        assert!(checks_json("listed\t1\ntable\t1\n").contains("Chưa biết: gõ thử"));
    }

    #[test]
    fn the_copied_report_has_settings_and_counts_but_no_tables() {
        let facts = format!("{GOOD}version\t0.1\nmacos\t27.3\nmacros\t3\nwords\t2\nrules\t1\n");
        let info = machine_info(&facts, "InputMethod\tVNI\n");
        assert!(info.starts_with("Ngó Sen 0.1 on macOS 27.3\n"), "{info}");
        assert!(info.contains("  InputMethod = VNI\n") && info.contains("  ModernStyle = 1 (default)\n"), "{info}");
        assert!(info.contains("abbreviations: 3, own words: 2, app rules: 1\n"), "{info}");
        assert!(info.contains("accessibility: granted\n"), "{info}");
        let info = machine_info("", "AutoCapitalizeAfterPunctuation\t1\n");
        assert!(info.contains("  CapitalizeLineStart = 1 (not stored)\n"), "{info}");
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
        assert!(json.starts_with("[{\"app\":\"com.google.chrome\",\"name\":\"Chrome\",\"off\":false,\"method\":\"VNI\",\"charset\":\"\",\"summary\":\"VNI\"}"), "{json}");
        assert!(json.contains("\"app\":\"com.apple.textedit\",\"name\":\"TextEdit\",\"off\":true,\"method\":\"\",\"charset\":\"\",\"summary\":\"Luôn tắt tiếng Việt\""), "{json}");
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
        assert_eq!(all.len(), OFFERED.len() + OWN.len(), "a row for a setting not offered: {all:?}");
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
        assert_eq!(meaning("TrayIcon", Some("1")), None);
    }

    #[test]
    fn vietnamese_is_typed_until_the_user_switches() {
        for stored in [None, Some(""), Some("yes")] {
            assert_eq!(meaning("Vietnamese", stored), Some("1"));
            assert_eq!(meaning("SwitchKey", stored), Some("option+z"));
        }
        assert_eq!(meaning("Vietnamese", Some("0")), Some("0"));
        assert_eq!(meaning("SwitchKey", Some("off")), Some("off"));
        assert!(kinds().contains("Vietnamese\tnumber\n") && kinds().contains("SwitchKey\ttext\n"));
    }

    #[test]
    fn option_z_switches_only_alone_and_when_chosen() {
        assert!(is_switch_key("", true, false));
        assert!(!is_switch_key("", false, false));
        assert!(!is_switch_key("", true, true));
        assert!(!is_switch_key("SwitchKey\toption+shift\n", true, false));
        assert!(!is_switch_key("SwitchKey\toff\n", true, false));
    }

    #[test]
    fn the_switch_has_its_rows_and_never_control() {
        assert!(row("", 0, "Vietnamese").toggle);
        let key = row("SwitchKey\toption+shift\n", 0, "SwitchKey");
        assert_eq!((key.value, key.values.len()), ("option+shift", key.choices.len()));
        assert!(key.help.contains("cùng lúc"));
        assert!(!key.choices.iter().any(|c| c.contains("Control")));
    }

    #[test]
    fn the_check_says_when_english_is_on() {
        assert!(checks_json("listed\t1\ntable\t1\nvietnamese\t0\n").contains("Đang gõ tiếng Anh"));
        assert!(!checks_json("listed\t1\ntable\t1\nvietnamese\t1\n").contains("Đang gõ tiếng Anh"));
    }

    #[test]
    fn rows_stand_under_the_headings_of_the_windows_page() {
        let titles = |page| sections("", page).into_iter().map(|s| s.title).collect::<Vec<_>>();
        assert_eq!(titles(0), ["", "", "Gõ thử"]);
        assert_eq!(titles(1), ["Gõ tắt", "Bớt phím"]);
        assert_eq!(titles(2), ["Sửa chữ", "Bảng mã và cách bỏ dấu", "Khác"]);
    }

    #[test]
    fn short_typing_is_off_where_the_input_method_has_none() {
        assert!(row("", 1, "ShortFinals").enabled);
        let both = row("InputMethod\tTelex + VNI\n", 1, "ShortFinals");
        assert_eq!(both.enabled, ngosen_settings::savings::has_short_typing("Telex + VNI"));
    }

    #[test]
    fn rows_have_the_names_of_the_other_editions() {
        assert_eq!(row("", 0, "FixTypos").label, "Sửa lỗi trượt phím");
        assert_eq!(row("", 2, "AutoNonVnRestore").label, "Giữ nguyên từ không phải tiếng Việt");
        let shown: String = ["", "FixTypos\t0\nGuessDiacritics\t0\nAutoNonVnRestore\t0\n"].map(pages_json).concat();
        for (old, new) in RENAMED {
            assert!(!shown.contains(old) && shown.contains(&format!("“{new}”")), "{old}");
        }
    }

    #[test]
    fn no_row_speaks_of_windows() {
        for page in ROW_PAGES {
            for r in rows("", page) {
                for word in ["Windows", "Start", "thanh tác vụ", "PowerPoint", "Word"] {
                    // "VNI Windows" is a charset's name.
                    assert!(!r.help.replace("VNI Windows", "").contains(word), "{}: {}", r.name, r.help);
                }
            }
        }
    }

    #[test]
    fn the_pages_are_json_the_window_can_read() {
        let json = pages_json("");
        assert!(json.starts_with("[{\"title\":\"Gõ chữ\",\"sections\":[{\"title\":\"\",\"items\":[{\"kind\":\"toggle\",\"name\":\"Vietnamese\""), "{json}");
        assert!(json.contains("{\"kind\":\"try\",\"label\":\"Gõ thử\""), "{json}");
        assert!(json.contains("\"title\":\"Gõ nhanh\"") && json.contains("\"title\":\"Nâng cao\""), "{json}");
        assert_eq!(quote("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
        assert_eq!(kinds().lines().next(), Some("InputMethod\ttext"));
        assert!(kinds().contains("ModernStyle\tnumber\n"));
    }

    #[test]
    fn another_computers_screen_is_off_until_the_user_says_otherwise() {
        for bundle in ["com.philandro.anydesk", "com.microsoft.rdc.macos", "com.TeamViewer.TeamViewer"] {
            assert!(for_app("", "", bundle).off, "{bundle}");
            let on = rule_set("", bundle, "Remote", Some(false), None, false);
            assert!(!for_app("", &on, bundle).off, "{bundle}");
            let off = rule_set(&on, bundle, "Remote", Some(true), None, false);
            assert!(for_app("", &off, bundle).off, "{bundle}");
            assert!(for_app("", &rule_removed(&on, bundle), bundle).off, "{bundle}");
        }
        for bundle in ["com.apple.TextEdit", "com.philandro.anydesk.other", ""] {
            assert!(!for_app("", "", bundle).off, "{bundle}");
        }
    }
}

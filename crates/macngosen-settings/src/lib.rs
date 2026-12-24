//! What the settings window on macOS shows and stores, taken from the table and the words Ngó Sen
//! on Windows uses, so that the two do not drift apart. Nothing here needs macOS.

use ngosen_settings::{keys, words};

/// The settings the macOS window offers so far, in no order. A setting of the table that is not
/// here has no effect on macOS yet, so the window must not show it.
pub const OFFERED: [&str; 2] = ["InputMethod", "ModernStyle"];

/// The input methods offered, as the Windows window offers them: the table still lists the ones
/// it no longer does.
pub const METHODS: [&str; 3] = ["Telex", "VNI", "Telex + VNI"];

/// One setting as the window needs it.
pub struct Setting {
    pub name: &'static str,
    /// Stored as a number (0 or 1, or a small count) rather than as text.
    pub number: bool,
    pub default: &'static str,
    pub values: Vec<&'static str>,
    /// What the window calls the setting.
    pub label: &'static str,
    /// What the window calls each value, in the order of `values`.
    pub choices: Vec<&'static str>,
    /// Keys and what they type, for each value; empty where there is none.
    pub examples: Vec<&'static str>,
}

pub fn setting(name: &str) -> Option<Setting> {
    if !OFFERED.contains(&name) {
        return None;
    }
    let spec = keys::spec(name)?;
    let values: Vec<&'static str> = match name {
        "InputMethod" => METHODS.to_vec(),
        _ => spec.values.clone(),
    };
    let named = words::choices(name);
    // The words follow the table's order; a setting without words of its own shows its values.
    let choices = if named.len() == spec.values.len() {
        values.iter().map(|v| named[spec.values.iter().position(|s| s == v).unwrap_or(0)]).collect()
    } else {
        values.clone()
    };
    let examples = match name {
        "InputMethod" => values.iter().map(|v| words::method_example(v)).collect(),
        _ => vec![],
    };
    Some(Setting { name: spec.name, number: spec.dword, default: spec.default, values, label: words::label(spec.name), choices, examples })
}

/// What a stored value means: the default when it is not set or not one of the values. macOS has
/// no installs from before the table, so nothing is read as an older default.
pub fn meaning(name: &str, stored: Option<&str>) -> Option<&'static str> {
    let setting = setting(name)?;
    let read = keys::spec(name)?.read(stored, true);
    Some(if setting.values.contains(&read) { read } else { setting.default })
}

/// The offered settings as JSON, for the window: a list of objects with the fields of [`Setting`].
pub fn table_json() -> String {
    let list = |items: &[&str]| items.iter().map(|i| quote(i)).collect::<Vec<_>>().join(",");
    let all: Vec<String> = OFFERED
        .iter()
        .filter_map(|name| setting(name))
        .map(|s| {
            format!(
                "{{\"name\":{},\"number\":{},\"default\":{},\"values\":[{}],\"label\":{},\"choices\":[{}],\"examples\":[{}]}}",
                quote(s.name),
                s.number,
                quote(s.default),
                list(&s.values),
                quote(s.label),
                list(&s.choices),
                list(&s.examples)
            )
        })
        .collect();
    format!("[{}]", all.join(","))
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
    fn every_offered_setting_is_in_the_table() {
        for name in OFFERED {
            let s = setting(name).unwrap_or_else(|| panic!("{name} is not in the table"));
            assert_eq!(s.values.len(), s.choices.len(), "{name}");
            assert!(s.values.contains(&s.default), "{name}");
            assert_ne!(s.label, name, "{name} has no words");
        }
    }

    #[test]
    fn the_input_methods_are_the_three_offered() {
        let s = setting("InputMethod").unwrap();
        assert_eq!(s.values, ["Telex", "VNI", "Telex + VNI"]);
        assert_eq!(s.examples, ["vieetj → việt", "vie6t5 → việt", "vieetj, vie6t5 → việt"]);
        assert!(!s.number);
    }

    #[test]
    fn the_tone_place_reads_as_on_windows() {
        let s = setting("ModernStyle").unwrap();
        assert_eq!((s.label, s.default, s.number), ("Cách bỏ dấu", "1", true));
        assert_eq!(s.choices, ["Kiểu mới: hoà, thuý", "Kiểu cũ: hòa, thúy"]);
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
        assert_eq!(meaning("FixTypos", Some("1")), None);
    }

    #[test]
    fn the_table_is_json_the_window_can_read() {
        let json = table_json();
        assert!(json.starts_with("[{\"name\":\"InputMethod\",\"number\":false,\"default\":\"Telex\""), "{json}");
        assert!(json.contains("\"choices\":[\"Kiểu mới: hoà, thuý\",\"Kiểu cũ: hòa, thúy\"]"), "{json}");
        assert_eq!(quote("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
    }
}

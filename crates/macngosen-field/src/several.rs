//! Where a text of several lines may be written, and how. Only applications measured, and only
//! while the box with the focus is known to hold several lines: a terminal would run each line, a
//! chat box may send the first one.

/// How the lines go in.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    /// Not here.
    No = 0,
    /// As one text.
    AtOnce = 1,
    /// As one text, then the caret is brought behind it with arrow keys pressed. Measured in Zalo
    /// 26.12.20: it stays in the first line. Return is never pressed, as it sends the message.
    ThenCaret = 2,
}

/// `focused`: the role of the box with the focus and its class names, separated by white space;
/// None when it is not known.
pub fn lines(bundle: &str, focused: Option<&str>) -> Lines {
    let mut parts = focused.unwrap_or_default().split_whitespace();
    if parts.next() != Some("AXTextArea") {
        return Lines::No;
    }
    match bundle {
        "com.apple.TextEdit" | "com.apple.Notes" => Lines::AtOnce,
        "com.vng.zalo" if parts.any(|class| class == "rich-input") => Lines::ThenCaret,
        _ => Lines::No,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_box_of_a_measured_application_takes_lines() {
        assert_eq!(lines("com.vng.zalo", Some("AXTextArea rich-input empty")), Lines::ThenCaret);
        assert_eq!(lines("com.apple.TextEdit", Some("AXTextArea")), Lines::AtOnce);
        assert_eq!(lines("com.apple.Notes", Some("AXTextArea ")), Lines::AtOnce);
        for (bundle, focused) in [
            ("com.vng.zalo", None),
            ("com.vng.zalo", Some("AXTextArea")),
            ("com.vng.zalo", Some("AXTextField rich-input")),
            ("com.apple.TextEdit", Some("AXTextField")),
            ("com.apple.TextEdit", Some("")),
            ("com.apple.Terminal", Some("AXTextArea")),
            ("com.google.Chrome", Some("AXTextArea rich-input")),
            ("", Some("AXTextArea")),
        ] {
            assert_eq!(lines(bundle, focused), Lines::No, "{bundle} {focused:?}");
        }
    }
}

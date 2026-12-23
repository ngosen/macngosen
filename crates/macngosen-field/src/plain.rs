//! Applications the user has chosen to type in without marks.

/// Whether `bundle` is named in `list`, one entry a line. An entry names a
/// whole bundle identifier, or its beginning when it ends in `*`.
pub fn listed(list: &str, bundle: &str) -> bool {
    !bundle.is_empty()
        && list.lines().map(str::trim).any(|entry| match entry.strip_suffix('*') {
            // A lone `*` would silence the input method everywhere.
            Some(start) => !start.is_empty() && bundle.starts_with(start),
            None => entry == bundle,
        })
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn a_whole_name_matches_only_itself() {
        assert!(listed("dev.warp.Warp-Stable", "dev.warp.Warp-Stable"));
        assert!(!listed("dev.warp.Warp", "dev.warp.Warp-Stable"));
        assert!(!listed("dev.warp.Warp-Stable", "dev.warp.Warp"));
    }

    #[test]
    fn a_star_at_the_end_matches_the_beginning() {
        assert!(listed("dev.warp.*", "dev.warp.Warp-Stable"));
        assert!(!listed("dev.warp.*", "dev.warpy"));
    }

    #[test]
    fn any_line_may_match() {
        assert!(listed("com.a\n com.b \ncom.c*", "com.b"));
        assert!(listed("com.a\ncom.b\ncom.c*", "com.cat"));
        assert!(!listed("com.a\ncom.b", "com.c"));
    }

    #[test]
    fn nothing_matches_everything() {
        for list in ["", "*", "\n\n", " * "] {
            assert!(!listed(list, "com.apple.TextEdit"), "{list:?}");
        }
        assert!(!listed("com.a", ""));
        assert!(!listed("", ""));
    }
}

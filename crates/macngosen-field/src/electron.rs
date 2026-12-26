//! What kind of box has the focus in an Electron application, from the
//! class names its focused element carries. The names were measured in
//! VS Code; a box that carries neither gets no rewriting.

/// The kind of the focused box.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Not known to take either way of typing.
    Other = 0,
    /// The code editor: text is edited in place.
    Editor = 1,
    /// A terminal: what is typed goes to a program and cannot be replaced.
    Terminal = 2,
    /// A terminal that mirrors the row on screen into its input box, as
    /// VS Code's does in its screen-reader mode. Measured: keys pressed for
    /// the user there get pieces of that row typed into the line.
    MirroredTerminal = 3,
}

/// `classes` is the element's class list, separated by white space; `held`
/// is how many characters the element says it holds and `caret` where its
/// caret stands, if it says.
///
/// Measured in VS Code's terminal: its ordinary input box fills as a line is
/// typed (0, 2, 12 characters) with the caret always at its end; mirroring,
/// it holds a whole row (120) with the caret inside it. A count alone cannot
/// tell the two apart; text after the caret can. A box that does not say
/// where its caret is counts as mirroring.
pub fn kind(classes: &str, held: u32, caret: Option<u32>) -> Kind {
    let mut found = Kind::Other;
    for class in classes.split_whitespace() {
        match class {
            // A terminal wins: an edit there adds text and removes none.
            "xterm-helper-textarea" => return if caret == Some(held) { Kind::Terminal } else { Kind::MirroredTerminal },
            "native-edit-context" => found = Kind::Editor,
            _ => {}
        }
    }
    found
}

/// The kind to type by, from what was `told` now and the kind the key before went by.
///
/// Measured: while VS Code shows its suggestions the focused element is a row of that list, and the
/// box typed into is told as another one in the middle of a word.
pub fn settled(told: Option<Kind>, before: Option<Kind>, mid_word: bool) -> Option<Kind> {
    match (told, before) {
        (None | Some(Kind::Other), Some(Kind::Editor | Kind::Terminal)) if mid_word => before,
        _ => told,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_and_the_terminal_are_told_apart() {
        assert_eq!(kind("native-edit-context", 0, Some(0)), Kind::Editor);
        assert_eq!(kind("xterm-helper-textarea", 0, Some(0)), Kind::Terminal);
    }

    #[test]
    fn an_unknown_or_missing_class_list_is_neither() {
        assert_eq!(kind("", 0, Some(0)), Kind::Other);
        assert_eq!(kind("input monaco-inputbox", 0, Some(0)), Kind::Other);
        assert_eq!(kind("native-edit-contexts", 0, Some(0)), Kind::Other);
    }

    #[test]
    fn other_classes_beside_the_known_one_do_not_hide_it() {
        assert_eq!(kind("a  native-edit-context b", 0, Some(0)), Kind::Editor);
    }

    #[test]
    fn a_terminal_with_text_after_its_caret_mirrors_the_screen() {
        assert_eq!(kind("xterm-helper-textarea", 0, Some(0)), Kind::Terminal);
        assert_eq!(kind("xterm-helper-textarea", 12, Some(12)), Kind::Terminal);
        assert_eq!(kind("xterm-helper-textarea", 120, Some(120)), Kind::Terminal);
        assert_eq!(kind("xterm-helper-textarea", 120, Some(0)), Kind::MirroredTerminal);
        assert_eq!(kind("xterm-helper-textarea", 120, Some(62)), Kind::MirroredTerminal);
        assert_eq!(kind("xterm-helper-textarea", 12, None), Kind::MirroredTerminal);
        // What an editor holds says nothing.
        assert_eq!(kind("native-edit-context", 5000, Some(3)), Kind::Editor);
    }

    #[test]
    fn a_box_that_claims_both_is_a_terminal() {
        assert_eq!(kind("native-edit-context xterm-helper-textarea", 0, Some(0)), Kind::Terminal);
    }

    #[test]
    fn a_list_that_opens_in_mid_word_does_not_change_the_box() {
        for before in [Kind::Editor, Kind::Terminal] {
            assert_eq!(settled(Some(Kind::Other), Some(before), true), Some(before));
            assert_eq!(settled(None, Some(before), true), Some(before));
            // Between words the answer counts.
            assert_eq!(settled(Some(Kind::Other), Some(before), false), Some(Kind::Other));
            assert_eq!(settled(None, Some(before), false), None);
        }
    }

    #[test]
    fn a_box_that_says_what_it_is_is_believed_at_once() {
        assert_eq!(settled(Some(Kind::Terminal), Some(Kind::Editor), true), Some(Kind::Terminal));
        assert_eq!(settled(Some(Kind::MirroredTerminal), Some(Kind::Terminal), true), Some(Kind::MirroredTerminal));
        assert_eq!(settled(None, Some(Kind::Other), true), None);
    }
}

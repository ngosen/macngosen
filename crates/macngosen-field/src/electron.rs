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
}

/// `classes` is the element's class list, separated by white space.
pub fn kind(classes: &str) -> Kind {
    let mut found = Kind::Other;
    for class in classes.split_whitespace() {
        match class {
            // A terminal wins: an edit there adds text and removes none.
            "xterm-helper-textarea" => return Kind::Terminal,
            "native-edit-context" => found = Kind::Editor,
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_and_the_terminal_are_told_apart() {
        assert_eq!(kind("native-edit-context"), Kind::Editor);
        assert_eq!(kind("xterm-helper-textarea"), Kind::Terminal);
    }

    #[test]
    fn an_unknown_or_missing_class_list_is_neither() {
        assert_eq!(kind(""), Kind::Other);
        assert_eq!(kind("input monaco-inputbox"), Kind::Other);
        assert_eq!(kind("native-edit-contexts"), Kind::Other);
    }

    #[test]
    fn other_classes_beside_the_known_one_do_not_hide_it() {
        assert_eq!(kind("a  native-edit-context b"), Kind::Editor);
    }

    #[test]
    fn a_box_that_claims_both_is_a_terminal() {
        assert_eq!(kind("native-edit-context xterm-helper-textarea"), Kind::Terminal);
    }
}

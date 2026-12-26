//! Whether the keys go to a Google Docs document.
//!
//! What the document answers changes once Backspace was pressed in it: the
//! caret moves on as in a field, while edits are still ignored. So it is
//! known by its window instead.

const NAMES: [&str; 2] = ["Google Docs", "Google Tài liệu"];

/// `title`: of the browser's focused window. `roles`: the Accessibility role
/// of the focused element, then those of its ancestors, nearest first,
/// white-space separated. Measured: Chrome names no focused element while
/// the document has the focus, Firefox one inside the page. The address bar
/// is above every page.
pub fn is_document(title: &str, roles: &str) -> bool {
    NAMES.iter().any(|name| title.contains(name)) && (roles.trim().is_empty() || roles.split_whitespace().any(|role| role == "AXWebArea"))
}

#[cfg(test)]
mod tests {
    use super::is_document;

    #[test]
    fn a_document_in_chrome_and_firefox() {
        assert!(is_document("Notes - Google Docs - Google Chrome", ""));
        assert!(is_document("Notes - Google Docs", "AXGroup AXGroup AXGroup AXWebArea AXScrollArea AXGroup AXWindow"));
        assert!(is_document("Ghi chú - Google Tài liệu", ""));
    }

    #[test]
    fn the_address_bar_above_a_document_is_not_it() {
        assert!(!is_document("Notes - Google Docs", "AXTextField AXGroup AXToolbar AXGroup AXWindow"));
        assert!(!is_document("Notes - Google Docs", "AXComboBox AXGroup AXToolbar AXWindow"));
    }

    #[test]
    fn other_pages() {
        assert!(!is_document("Budget - Google Sheets", ""));
        assert!(!is_document("", ""));
    }
}

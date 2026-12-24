//! Whether the box with the focus in a Chromium browser is its address bar.

/// `roles`: the Accessibility role of the focused element, then those of
/// its ancestors, nearest first, white-space separated. Measured in Chrome
/// and Edge: the address bar is a text field inside the window's toolbar; a
/// field of a page has the page's web area above it.
pub fn is_address_bar(roles: &str) -> bool {
    let mut roles = roles.split_whitespace();
    if roles.next() != Some("AXTextField") {
        return false;
    }
    for role in roles {
        match role {
            "AXToolbar" => return true,
            "AXWebArea" => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::is_address_bar;

    #[test]
    fn a_text_field_in_the_toolbar_is_the_address_bar() {
        assert!(is_address_bar("AXTextField AXGroup AXToolbar AXGroup AXGroup AXGroup AXGroup AXWindow AXApplication"));
    }

    #[test]
    fn a_field_of_a_page_is_not() {
        assert!(!is_address_bar("AXTextField AXGroup AXWebArea AXScrollArea AXGroup AXGroup AXToolbar"));
        assert!(!is_address_bar("AXWebArea AXScrollArea AXGroup AXGroup"));
        assert!(!is_address_bar("AXTextArea AXGroup AXToolbar"));
    }

    #[test]
    fn a_chain_that_reaches_neither_is_not() {
        assert!(!is_address_bar("AXTextField AXGroup AXGroup"));
        assert!(!is_address_bar(""));
    }
}

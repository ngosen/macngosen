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
    // A page can have a toolbar of its own: the whole way up to the window
    // must be free of a web area.
    let (mut toolbar, mut window) = (false, false);
    for role in roles {
        match role {
            "AXToolbar" => toolbar = true,
            "AXWebArea" => return false,
            "AXWindow" => {
                window = true;
                break;
            }
            _ => {}
        }
    }
    toolbar && window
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
        assert!(!is_address_bar("AXTextArea AXGroup AXToolbar AXWindow"));
        // A toolbar that is part of a page.
        assert!(!is_address_bar("AXTextField AXToolbar AXGroup AXWebArea AXScrollArea AXGroup AXWindow AXApplication"));
    }

    #[test]
    fn a_chain_that_reaches_neither_is_not() {
        assert!(!is_address_bar("AXTextField AXGroup AXGroup"));
        assert!(!is_address_bar("AXTextField AXGroup AXToolbar AXGroup"));
        assert!(!is_address_bar("AXTextField AXGroup AXGroup AXWindow"));
        assert!(!is_address_bar(""));
    }
}

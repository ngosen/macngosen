//! Remembers a password prompt after its session has ended.
//!
//! Inside a native password field macOS switches to a Latin keyboard, which
//! ends the input method's session. When the application then shows the
//! password in an ordinary field, a new session begins, and a ban that lived
//! in the old session is gone while the password is still under the caret.

use crate::Answer;

/// Which application was last seen holding Secure Input while in front.
#[derive(Debug, Default)]
pub struct PasswordMemory {
    tainted: Option<i32>,
}

impl PasswordMemory {
    pub fn new() -> Self {
        Self::default()
    }

    /// One look at the machine: the application in front, and whether it
    /// holds Secure Input. Called on a timer, with or without a session.
    pub fn sample(&mut self, front: i32, holds: Answer) {
        // Leaving the application is what ends the memory: a field cannot be
        // told from the next one, an application can.
        if self.tainted.is_some_and(|app| app != front) {
            self.tainted = None;
        }
        if holds != Answer::No {
            self.tainted = Some(front);
        }
    }

    /// Whether a session starting in `app` must start banned.
    pub fn tainted(&self, app: i32) -> bool {
        self.tainted == Some(app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_prompt_is_remembered_after_it_closes() {
        let mut memory = PasswordMemory::new();
        memory.sample(7, Answer::No);
        assert!(!memory.tainted(7));
        memory.sample(7, Answer::Yes);
        // "Show password": Secure Input is off, the application is the same.
        memory.sample(7, Answer::No);
        memory.sample(7, Answer::No);
        assert!(memory.tainted(7));
        assert!(!memory.tainted(8));
    }

    #[test]
    fn leaving_the_application_ends_the_memory() {
        let mut memory = PasswordMemory::new();
        memory.sample(7, Answer::Yes);
        memory.sample(8, Answer::No);
        assert!(!memory.tainted(7) && !memory.tainted(8));
        memory.sample(7, Answer::No);
        assert!(!memory.tainted(7));
    }

    #[test]
    fn a_holder_that_cannot_be_told_counts_as_a_prompt() {
        let mut memory = PasswordMemory::new();
        memory.sample(7, Answer::Unknown);
        memory.sample(7, Answer::No);
        assert!(memory.tainted(7));
    }

    #[test]
    fn a_prompt_in_the_application_returned_to_is_remembered_afresh() {
        let mut memory = PasswordMemory::new();
        memory.sample(7, Answer::Yes);
        memory.sample(8, Answer::Yes);
        assert!(memory.tainted(8) && !memory.tainted(7));
    }
}

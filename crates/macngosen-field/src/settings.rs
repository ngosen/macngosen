//! The typing settings the user can choose. The engine keeps one set for
//! the whole process.

use std::sync::atomic::{AtomicU64, Ordering};

use wingosen_typing::{TypingSettings, set_settings};

/// The input methods offered, by the names the engine knows them by.
pub const METHODS: [&str; 3] = ["Telex", "VNI", "Telex + VNI"];

static CHANGES: AtomicU64 = AtomicU64::new(0);

/// Takes up `method` (any case; a name not offered types Telex) and where
/// the tone mark goes. Returns the index in [`METHODS`] of what is in use.
pub fn apply(method: &str, modern_tone: bool) -> usize {
    let index = METHODS.iter().position(|m| m.eq_ignore_ascii_case(method.trim())).unwrap_or(0);
    set_settings(TypingSettings {
        input_method: METHODS[index].to_owned(),
        modern_tone_place: modern_tone,
        ..TypingSettings::default()
    });
    CHANGES.fetch_add(1, Ordering::Relaxed);
    index
}

/// Counts the changes: a word built before the last one types by old rules.
pub(crate) fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

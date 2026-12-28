//! The typing settings the user can choose. The engine keeps one set for
//! the whole process.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use wingosen_typing::{CapitalOptions, QuickOptions, TypingSettings, bracket_mode, set_settings, w2u_mode};

/// The input methods offered, by the names the engine knows them by.
pub const METHODS: [&str; 3] = macngosen_settings::METHODS;

static CHANGES: AtomicU64 = AtomicU64::new(0);
/// What the engine was last given, to tell a change from the same again.
static APPLIED: Mutex<Option<(TypingSettings, QuickOptions, CapitalOptions)>> = Mutex::new(None);

/// Takes up the stored settings: on each line a name of the settings table,
/// a tab and the value. A setting that is not there, or whose value the
/// table does not know, types by its default. Returns the index in
/// [`METHODS`] of the input method in use.
pub fn apply_stored(stored: &str) -> usize {
    let value = |name: &str| macngosen_settings::value(stored, name).unwrap_or("");
    let method = value("InputMethod");
    let defaults = TypingSettings::default();
    let settings = TypingSettings {
        input_method: method.to_owned(),
        modern_tone_place: value("ModernStyle") == "1",
        restore_non_vietnamese: value("AutoNonVnRestore") == "1",
        prefers_english: value("PreferEnglish") == "1",
        w2u: w2u_mode(value("W2U")).unwrap_or(defaults.w2u),
        brackets: bracket_mode(value("BracketTransform")).unwrap_or(defaults.brackets),
        short_finals: value("ShortFinals") == "1",
        short_onsets: value("ShortOnsets") == "1",
        output_charset: value("OutputCharset").to_owned(),
        ..defaults
    };
    FIX_MISSPELLINGS.store(value("FixMisspellings") != "0", Ordering::Relaxed);
    wingosen_typing::set_raw_after_slash(value("RawWordAfterSlash") != "0");
    let quick = QuickOptions {
        double_space: value("DoubleSpaceToPeriod") == "1",
        double_hyphen: value("DoubleHyphenToEmDash") == "1",
    };
    *LOCK_KEY.lock().unwrap_or_else(PoisonError::into_inner) = wingosen_typing::lock_word_key(Some(value("LockWordKey"))).flatten();
    let capitals = CapitalOptions {
        after_punctuation: value("AutoCapitalizeAfterPunctuation") == "1",
        start_of_text: value("CapitalizeLineStart") == "1",
    };
    let mut applied = APPLIED.lock().unwrap_or_else(PoisonError::into_inner);
    if applied.as_ref() != Some(&(settings.clone(), quick, capitals)) {
        set_settings(in_unicode(&settings, UNICODE_ONLY.load(Ordering::Relaxed)));
        *applied = Some((settings, quick, capitals));
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
    METHODS.iter().position(|m| *m == method).unwrap_or(0)
}

/// Takes up the table of abbreviations: a line each, the abbreviation, a tab and its text.
/// `capitalize` gives the text the case the abbreviation was typed in.
pub fn apply_macros(on: bool, capitalize: bool, table: &str) {
    // The shared code rebuilds only on a change and tells the words itself.
    wingosen_typing::set_macros(on, capitalize, macngosen_settings::templates::for_engine(table));
}

/// Switches the chat abbreviations the core ships ("ko" for "không"). `kept`: the file of those
/// the user keeps as typed, which the engine also counts take-backs in; None for no such file.
pub fn apply_chat(on: bool, kept: Option<&std::path::Path>) {
    wingosen_typing::set_chat_shorthand(on, kept);
}

/// Takes up the user's own words (a line each), which count as Vietnamese: never given back as
/// the keys typed, never fixed into another word. Switched off, there are none.
pub fn apply_words(on: bool, words: &str) {
    static GIVEN: Mutex<Option<Vec<String>>> = Mutex::new(None);
    let stored: Vec<String> = if on { words.lines().map(str::to_owned).collect() } else { Vec::new() };
    let words = wingosen_typing::dictionary_words(&stored);
    let mut given = GIVEN.lock().unwrap_or_else(PoisonError::into_inner);
    if given.as_ref() != Some(&words) {
        wingosen_typing::set_dictionary_words(&words);
        *given = Some(words);
        // A word being typed was judged by the older lists.
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Takes up the settings for the application `bundle`: the stored ones with what its rule among
/// `rules` (a line each) changes. Returns the index of the input method in use there, and whether
/// the application is switched off.
pub fn apply_for(stored: &str, rules: &str, bundle: &str) -> (usize, bool) {
    let app = macngosen_settings::for_app(stored, rules, bundle);
    (apply_stored(&app.stored), app.off)
}

/// Takes up `method` (any case; a name not offered types Telex) and where
/// the tone mark goes, with every other setting at its default.
pub fn apply(method: &str, modern_tone: bool) -> usize {
    apply_stored(&format!("InputMethod\t{}\nModernStyle\t{}\n", method.trim(), u8::from(modern_tone)))
}

/// Counts the changes: a word built before the last one types by old rules.
pub(crate) fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// Whether Space puts mixed-up hỏi and ngã right: on unless stored as 0.
static FIX_MISSPELLINGS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub(crate) fn fixes_misspellings() -> bool {
    FIX_MISSPELLINGS.load(Ordering::Relaxed)
}

/// Whether two spaces make a period and two hyphens a long dash.
pub(crate) fn quick() -> QuickOptions {
    APPLIED.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|a| a.1).unwrap_or_default()
}

/// Which capitals are typed for the user.
pub(crate) fn capitals() -> CapitalOptions {
    APPLIED.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|a| a.2).unwrap_or_default()
}

static GUESS: Mutex<wingosen_typing::GuessOptions> =
    Mutex::new(wingosen_typing::GuessOptions { marks: false, fixing: wingosen_typing::Fixing::Off });

/// Takes up what the word store does (add marks, fix mistyped words) and whether it learns.
/// With nothing to do the store is not opened; once open it stays open.
pub fn apply_guess(options: wingosen_typing::GuessOptions, learn: bool, keep_after: u8) {
    wingosen_typing::set_learning(learn && options.any(), keep_after);
    let mut applied = GUESS.lock().unwrap_or_else(PoisonError::into_inner);
    if *applied != options {
        *applied = options;
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Opens the word store on a thread of its own, once per process: the table and the names
/// list shipped with the input method, and the file it learns into.
pub fn open_store(table: std::path::PathBuf, names: std::path::PathBuf, learned: std::path::PathBuf) {
    wingosen_typing::preload_store(
        move || {
            let read = |path: &std::path::Path| std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()));
            // One process types for every application on macOS: the table is simply read.
            let table: wingosen_typing::SharedTable = std::sync::Arc::new(read(&table)?);
            Ok(wingosen_typing::StoreFiles { table, extras: read(&names)?, learned })
        },
        |_| {},
    );
}

/// What the word store does, and the store once it is open.
pub(crate) fn guess() -> (wingosen_typing::GuessOptions, Option<&'static wingosen_typing::Store>) {
    let options = *GUESS.lock().unwrap_or_else(PoisonError::into_inner);
    (options, if options.any() { wingosen_typing::store() } else { None })
}

/// The key a tap of which keeps the word as shown; Ctrl until settings say otherwise.
static LOCK_KEY: Mutex<Option<wingosen_typing::TapKey>> = Mutex::new(Some(wingosen_typing::TapKey::Ctrl));

pub(crate) fn lock_key() -> Option<wingosen_typing::TapKey> {
    *LOCK_KEY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the engine types Unicode whatever charset is stored: in a terminal, which shows
/// Unicode only.
static UNICODE_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn in_unicode(settings: &TypingSettings, unicode: bool) -> TypingSettings {
    let mut settings = settings.clone();
    if unicode {
        settings.output_charset = TypingSettings::default().output_charset;
    }
    settings
}

/// Says whether the key about to be typed goes to a terminal. The engine has one set of
/// settings for the process, so a stored old charset is put aside there and taken up again
/// in the next ordinary field; with Unicode stored this does nothing.
pub(crate) fn type_unicode(here: bool) {
    let applied = APPLIED.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((settings, ..)) = applied.as_ref() else { return };
    if UNICODE_ONLY.swap(here, Ordering::Relaxed) != here && in_unicode(settings, true) != *settings {
        set_settings(in_unicode(settings, here));
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

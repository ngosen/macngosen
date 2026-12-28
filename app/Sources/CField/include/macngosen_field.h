// The C interface of crates/macngosen-field. Keep in step with src/ffi.rs.
#ifndef MACNGOSEN_FIELD_H
#define MACNGOSEN_FIELD_H

#include <stddef.h>
#include <stdint.h>

#define MNF_ABI_VERSION 44
#define MNF_PASS 0
#define MNF_REPLACE 1
#define MNF_ERROR (-1)
#define MNF_KEY_CHAR 0
#define MNF_KEY_ENTER 1
// Backspace, asked only when mnf_can_take_back says 1: an edit that brings back
// what the last word end changed, or MNF_PASS for one that erases as usual.
#define MNF_KEY_BACKSPACE 2
// A tap of the lock key: keeps the word, or swaps it between its marks and its keys.
#define MNF_KEY_LOCK 3
// UTF-16 units to read before the caret. Chromium answers nothing to a question for more than 100.
#define MNF_READ_UTF16 96
// How long an application gets to show an edit before it counts as lost: a busy one takes long.
#define MNF_SETTLE_MS 2000

typedef struct MnfField MnfField;

// Answers: 0 no, 1 yes, anything else unknown.
typedef struct {
    uint8_t secure_input;
    uint8_t password;
    uint8_t document_access;
    uint8_t has_selection;
    uint64_t caret;
    uint64_t selection_len;
    const uint16_t *before;
    size_t before_len;
    // 0: cannot be read. 1: nothing after the caret. 2: `after` holds it.
    uint8_t after_state;
    uint32_t after;
    // Not 0 when the application is known to describe its text wrongly.
    uint8_t distrusted;
    // Not 0 when the application is a terminal: a password ban ends there
    // with the prompt.
    uint8_t terminal;
    // Whether a terminal of the application hides typed input: 0 no, 1 yes,
    // 2 unknown. 0 outside terminals.
    uint8_t hidden_input;
    // Not 0 for a browser where no answer about the character after the
    // caret means the end of the text.
    uint8_t browser;
    // Not 0 for an application whose answers lag behind its text: only a
    // word typed in this session is edited, while the answers agree with it.
    uint8_t lagging;
    // Not 0 when no key went through the session for a while: a lagging
    // application may then describe text that has since changed.
    uint8_t idle;
    // Not 0 when the application answers with the old text after an edit
    // until a key goes through to it.
    uint8_t keeps_old_answer;
    // Not 0 when the focused box is known to be a browser's address bar.
    uint8_t address_bar;
    // Not 0 when Shift is down: a space typed with it leaves the word as typed.
    uint8_t shift;
} MnfReading;

typedef struct {
    size_t delete_utf16;
    // Selected text after the caret that the edit replaces as well.
    size_t delete_after_utf16;
    uint16_t *insert;
    size_t insert_len;
    size_t read_back_utf16;
    uint8_t pass_key;
} MnfEdit;

uint32_t mnf_abi_version(void);
MnfField *mnf_new(void);
void mnf_free(MnfField *field);
void mnf_activated(MnfField *field);
void mnf_moved(MnfField *field);
/* 1 when the keys typed end in the abbreviation of a template. Reads no text. */
uint8_t mnf_template_due(const MnfField *field);
/* A modifier went down (1) or up (0): key 1 Control, 2 Shift, else another modifier. A tap of
   the lock key alone keeps the word as it is shown. */
// 1 when this completes a tap of the lock key: then mnf_key with MNF_KEY_LOCK where the field is
// edited in place, else mnf_lock.
uint8_t mnf_modifier(MnfField *field, uint8_t key, uint8_t down, uint64_t now_ms);
void mnf_erased(MnfField *field);
/* mnf_switch_key: whether Z with these modifiers switches the language, `stored` as for the pages.
   mnf_switch_tap: the modifiers held now (other: Control or Command) and how many key presses, clicks and scrolls
   there have been. 1 when this completes a tap of Option and Shift together. */
uint8_t mnf_switch_key(const char *stored, uint8_t option, uint8_t other);
uint8_t mnf_switch_tap(uint8_t option, uint8_t shift, uint8_t other, uint64_t inputs, uint64_t now_ms);
void mnf_password_seen(MnfField *field);
// The row of the decision table that refused the last key, 0 for none.
uint32_t mnf_refusal(const MnfField *field);
int32_t mnf_key(MnfField *field, uint8_t key_kind, uint32_t key, const MnfReading *reading, MnfEdit *out);
void mnf_edit_free(uint16_t *insert, size_t len);
// 1 confirmed, 0 not confirmed (banned), 2 text as it was: read again later and call mnf_settle.
int32_t mnf_written(MnfField *field, const uint16_t *read_back, size_t len, uint8_t has_caret, uint64_t caret);
// 1 shown or settled already, 0 not shown (banned).
// Names the edit just made, for mnf_settle.
uint64_t mnf_edit_serial(const MnfField *field);
// A look before mnf_settle: 1 shown or settled already, 0 not yet (nothing changes).
int32_t mnf_peek(MnfField *field, uint64_t serial, const uint16_t *read_back, size_t len, uint8_t has_caret, uint64_t caret);
int32_t mnf_settle(MnfField *field, uint64_t serial, const uint16_t *read_back, size_t len, uint8_t has_caret, uint64_t caret);

// Terminals that give an input method nothing to read: the word is the one
// remembered from the keys typed.
typedef struct MnfConsole MnfConsole;
typedef struct {
    uint16_t *text;
    size_t len;
} MnfText;

// A word changed around the caret, which stays between the two parts. Free both texts with
// mnf_edit_free.
typedef struct {
    size_t before_utf16;
    size_t after_utf16;
    MnfText before;
    MnfText after;
} MnfInWord;

// A key typed right before a letter: MNF_REPLACE when it changes the tone of the word around the
// caret, else the key is for mnf_key. `after`: the text from the caret on. `clicked`: whether
// there was a click since the last key typed.
int32_t mnf_in_word(MnfField *field, uint32_t key, const MnfReading *reading, const uint16_t *after, size_t after_len, uint8_t clicked, MnfInWord *out);

// The template a Space writes out now: MNF_REPLACE with delete_utf16 and the text in `out`, else the
// Space is for mnf_key. Free the text with mnf_edit_free.
int32_t mnf_template(MnfField *field, const MnfReading *reading, MnfEdit *out);
// How a text of several lines goes into the box with the focus: 0 not at all, 1 as one text, 2 as
// one text with the caret to be brought behind it. `focused`: its role and class names.
uint8_t mnf_lines(const char *bundle, const char *focused);

MnfConsole *mnf_console_new(void);
void mnf_console_free(MnfConsole *console);
void mnf_console_forget(MnfConsole *console);
// A key that typed this character (a line feed for Enter) went to the application, not to the
// composed words: only whether a word starts with `/` is followed on.
void mnf_console_passed(MnfConsole *console, uint32_t scalar);
// The word stays as it is shown.
void mnf_lock(MnfField *field, MnfConsole *console);

// Diagnostics: how many of the terminals held by process `app` gave each
// answer (not ours, shows, hides, unreadable). `out` holds four counters.
// Returns 0 when unavailable.
uint8_t mnf_tty_census(int32_t app, uint32_t *out);
// Whether a terminal held by process `app` hides typed input: 0 no, 1 yes, 2 unknown.
uint8_t mnf_app_hides_input(int32_t app);
void mnf_console_erased(MnfConsole *console);
// MNF_REPLACE: swallow the key and hand `out` to the terminal, then mnf_edit_free it.
int32_t mnf_console_key(MnfConsole *console, uint32_t key, int32_t app, MnfText *out);
// Enter goes to a terminal. MNF_REPLACE, only with an `out`: hand it over with the Enter,
// then mnf_edit_free it.
int32_t mnf_console_enter(MnfConsole *console, int32_t app, MnfText *out);

// Edits made with pressed keys, put right when keys of the user's got in between.
typedef struct MnfPressed MnfPressed;
MnfPressed *mnf_pressed_new(void);
void mnf_pressed_free(MnfPressed *pressed);
void mnf_pressed_forget(MnfPressed *pressed);
// A character that went to the terminal as it is; 0 for a Backspace.
void mnf_pressed_typed(MnfPressed *pressed, uint32_t key);
// An edit of mnf_console_key; `leaked`: the character its key types all the same, or 0.
// MNF_REPLACE: press `out` now, then mnf_edit_free it. MNF_PASS: it follows by itself.
int32_t mnf_pressed_edit(MnfPressed *pressed, uint32_t leaked, const uint16_t *text, size_t len, MnfText *out);
// A pressed Backspace is back. MNF_REPLACE: the last one, and keys got in between: press `out`.
int32_t mnf_pressed_back(MnfPressed *pressed, MnfText *out);

// The line up to the caret as the terminal shows it after the last key; null when unreadable.
void mnf_console_screen(MnfConsole *console, const uint16_t *line, size_t len);
// What kept the last key from rewriting its word: 0 nothing, 1 hidden input, 2 the
// terminals could not be asked.
uint8_t mnf_console_kept(const MnfConsole *console);
// The same for a word composed as marked text: the erase characters in
// `out` shorten the composed word, not the field.
// `terminal`: 1 where the application is a terminal, with the rules of mnf_console_key.
int32_t mnf_word_key(MnfConsole *console, uint32_t key, uint8_t terminal, MnfText *out);
// 1 when rewriting is banned for the session.
uint8_t mnf_banned(const MnfField *field);

/* 1 when the user's list of applications to type in without marks
 * (one entry a line; a trailing * matches a beginning) names the bundle. */
uint8_t mnf_plain_app(const char *list, const char *bundle);

// Takes up the settings for the application in front: `stored` (on each
// line a name of the settings table, a tab and the value) with what the rule
// of `bundle` among `rules` changes. Returns the index of the input method in
// use there (0 Telex, 1 VNI, 2 Telex + VNI), plus 128 when the application is
// switched off.
uint8_t mnf_settings_app(const char *stored, const char *rules, const char *bundle);

// The rules of single apps with one thing changed for `bundle`: `off` (0, 1,
// -1 leaves it) or `method` (empty: as all apps; null leaves it). A rule that
// says nothing goes unless keep_empty is 1. Give the result to mnf_string_free.
char *mnf_rules_set(const char *rules, const char *bundle, const char *name,
                    int8_t off, const char *method, uint8_t keep_empty);
// As mnf_rules_set, for the charset of `bundle` (empty: as all apps).
char *mnf_rules_charset(const char *rules, const char *bundle, const char *name,
                        const char *charset, uint8_t keep_empty);
char *mnf_rules_removed(const char *rules, const char *bundle);
// The rules for the window, as JSON. Give the result to mnf_string_free.
char *mnf_rules_json(const char *rules);

// `text` converted by the Convert settings among `stored`: the line to show
// under the result, a line break, then the result. Give it to mnf_string_free.
char *mnf_convert(const char *stored, const char *text);

// Whether Control+F9 with these modifiers converts the selection, and the
// selection converted: null when it stays. Give it to mnf_string_free.
unsigned char mnf_convert_key(const char *stored, unsigned char shift, unsigned char option, unsigned char command);
char *mnf_convert_selection(const char *stored, const char *text);

// The backup file of everything in `state`, or null. Give it to mnf_string_free.
char *mnf_backup(const char *state, const char *made);
// A backup file restored over `state`: "ok", what to say and the new state on
// lines of their own, or "no" and why. Give it to mnf_string_free.
char *mnf_restore(const char *state, const uint8_t *bytes, size_t len, const char *name);
// A restore taken back, from the states before it, after it and now: what to
// say and the new state on lines of their own, or null. Give it to mnf_string_free.
char *mnf_undo_restore(const char *before, const char *restored, const char *now);

// Takes up the table of abbreviations (a line each: abbreviation, tab, text)
// as the stored settings switch it. 1 when it is on and has a text of several lines.
uint8_t mnf_macros(const char *stored, const char *table);
// The table's editing, in Rust. Strings returned go to mnf_string_free.
// View: JSON {button, usable, hint, template, count, rows}; `editing` null when adding.
char *mnf_macro_view(const char *table, const char *editing, const char *key, const char *text, const char *wanted);
// What to say, a line break, the new table; put gives null for a line that is not usable.
char *mnf_macro_put(const char *table, const char *editing, const char *key, const char *text);
// The sheet of a template: JSON {usable, changed, problem, in_key, size}; `opened` null for a new one.
char *mnf_template_view(const char *table, const char *opened, const char *key, const char *text);
char *mnf_template_put(const char *table, const char *opened, const char *key, const char *text);
char *mnf_macro_without(const char *table, const char *key);
// "ok", what to say and the table on lines of their own; or "no" and why.
char *mnf_macro_import(const char *table, const uint8_t *bytes, size_t len, const char *name);
// The file UniKey reads (unikey 1) or a copy that keeps every line.
char *mnf_macro_file(const char *table, uint8_t unikey);

// 1 when a Backspace now may bring back what the last word end changed.
uint8_t mnf_can_take_back(const MnfField *field);
// Switches the chat abbreviations as the stored settings say; `file` counts
// those kept as typed (its folder must exist).
/* The user's own words, a line each: taken up when the stored settings switch them on. */
void mnf_words(const char *stored, const char *words);
/* JSON for the box that adds a word. Free with mnf_string_free. */
char *mnf_mine_view(const char *stored, const char *words, const char *typed);
/* What to say, a line break, the new words; mnf_mine_put is null when the word cannot be added. */
char *mnf_mine_put(const char *words, const char *typed);
char *mnf_mine_without(const char *words, const char *word);
/* The word store: what the stored settings ask of it, the files shipped with the input method
   and the file it learns into. Opens it when it has something to do; saves when a save is due. */
void mnf_guess(const char *stored, const char *table, const char *names, const char *learned);
/* Saves what the word store learned. */
void mnf_learned_save(void);
/* JSON of the new words the word store learned. Free with mnf_string_free. */
char *mnf_learned_view(const char *table, const char *names, const char *learned, const char *wanted);
/* Forgets one learned word, or all of them when word is null: what to say. Free with mnf_string_free. */
char *mnf_learned_forget(const char *table, const char *names, const char *learned, const char *word);
/* The machine check as JSON, and the report to copy, from facts the window gathered (a line
   each: name, tab, value). Free with mnf_string_free. */
char *mnf_checks(const char *facts);
char *mnf_machine_info(const char *facts, const char *stored);
void mnf_chat(const char *stored, const char *file);
// JSON [{key, text, kept}]; give it to mnf_string_free.
char *mnf_chat_list(const char *file);
uint8_t mnf_chat_keep(const char *file, const char *key, uint8_t keep);
// The kept abbreviations, a line each; give it to mnf_string_free.
char *mnf_chat_kept(const char *file);
uint8_t mnf_chat_set_kept(const char *file, const char *keys);

// How each setting is stored: name, tab, "number" or "text", a line each.
// Lives as long as the process.
const char *mnf_settings_kinds(void);

// The pages of the settings window for the stored settings, as JSON. Give
// the string back to mnf_string_free.
char *mnf_settings_pages(const char *stored);
void mnf_string_free(char *text);

// What a stored value of a setting means: one of its values, the default
// when `stored` is null or unknown. Null when the setting is not offered.
const char *mnf_setting_meaning(const char *name, const char *stored);
// What to store for `name` to mean `value` among `stored`: a name, a tab and
// the value on each line, or a name alone to remove it. Free with
// mnf_string_free.
char *mnf_setting_change(const char *stored, const char *name, const char *value);

// Whether a newer version is out. The address that lists the releases, and the newest one its
// answer offers: empty for none, null when the answer is no list of releases.
const char *mnf_update_list(void);
char *mnf_update_newest(const char *list);
// `latest` when it is newer than `running`, else null; the page of a version. Free the strings
// with mnf_string_free.
char *mnf_update_offered(const char *latest, const char *running);
char *mnf_update_page(const char *version);
// 1 when it is time to ask again; seconds since 1970, `last` 0 for never.
uint8_t mnf_update_due(uint64_t now, uint64_t last);

// The kind of box whose class list (white-space separated) this is, that
// holds this many characters and has its caret there (negative: not said):
// 0 other, 1 editor, 2 terminal, 3 terminal mirroring the screen.
uint8_t mnf_box_kind(const char *classes, uint32_t held, int64_t caret);

// The kind to type by, from the one told now and the one of the last key
// (negative: not known). Between two letters of a word (mid_word) an answer
// that names neither an editor nor a terminal does not change it.
int8_t mnf_box_settled(int8_t told, int8_t before, uint8_t mid_word);
// 1 when these roles (the focused element's, then its ancestors', nearest
// first, white-space separated) are those of a browser's address bar.
uint8_t mnf_address_bar(const char *roles);
// 1 when a browser window with this title, the focus on an element with these
// roles ("" when none has it), takes keys into a Google Docs document.
uint8_t mnf_docs_page(const char *title, const char *roles);
// The process that holds the terminals of application pid, or 0.
int32_t mnf_tty_holder(int32_t pid);

// Recognises a field that shows a stand-in for its text (the caret stays
// at 1 whatever is typed).
typedef struct MnfStandIn MnfStandIn;
MnfStandIn *mnf_standin_new(void);
void mnf_standin_free(MnfStandIn *standin);
// Before a key: 0 edit in place, 1 compose as marked text, 2 compose over
// the one character before the caret.
uint8_t mnf_standin_look(MnfStandIn *standin, uint8_t has_caret, uint64_t caret, uint64_t selected, size_t before_chars);
// mnf_word_key where the application is composed everywhere: the word end may also write a chat
// abbreviation out and take the word store's changes.
// `plain_space`: 1 for a space typed without Shift, which may also fix the word; 0 for any other key
// and for a space that only stands in for the end of the word.
int32_t mnf_composed_key(MnfConsole *console, uint32_t key, uint8_t plain_space, MnfText *out);
// 1 when a Backspace now may bring back what the last composed word's end changed.
uint8_t mnf_composed_can_take_back(const MnfConsole *console);
// The edit for that Backspace: MNF_REPLACE with the units to remove before the caret in *del and
// the text to put there in out; the Backspace then goes through. MNF_PASS: nothing to bring back.
int32_t mnf_composed_take_back(MnfConsole *console, const uint16_t *before, size_t before_len, size_t *del, MnfText *out);
// A letter or digit that goes into a composed word: the capital to compose in its place, or 0.
uint32_t mnf_composed_letter(MnfField *field, uint32_t key);
// 1 when the application bundle at path is built on Electron. Quick.
uint8_t mnf_is_electron(const char *path);
// 1 when it is typed into by the rules of Chrome. Reads the whole bundle: not for the thread that
// handles keys.
uint8_t mnf_types_like_chrome(const char *path);
// 1 when every word in the application is composed as marked text.
uint8_t mnf_composes_everywhere(uint8_t chromium, uint8_t accessibility);
// After a key typed as it is; starts_word for a letter after a non-letter.
void mnf_standin_typed(MnfStandIn *standin, uint8_t starts_word);
void mnf_standin_broke(MnfStandIn *standin);

// A memory of password prompts for the whole process: "show password"
// activates a session, and activation lifts the ban of the one before.
typedef struct MnfMemory MnfMemory;
MnfMemory *mnf_memory_new(void);
void mnf_memory_free(MnfMemory *memory);
// `holds`: whether application `front` holds Secure Input (0 no, 1 yes, 2 cannot be told).
void mnf_memory_sample(MnfMemory *memory, int32_t front, uint8_t holds);
// 1 when a session starting in application `app` must start banned.
uint8_t mnf_memory_tainted(const MnfMemory *memory, int32_t app);

#endif

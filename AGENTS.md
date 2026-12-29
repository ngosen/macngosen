# macngosen — agent notes

Delta on top of the workspace `AGENTS.md`. macOS input method for Ngó Sen.

## Status

An input method that rewrites the word before the caret in place where the field allows it, and
passes keys through everywhere else. The input menu of macOS carries the settings, under the
input source's name and only while a session of this input method is live in the application in
front: the input method (Telex, VNI, Telex + VNI), where the tone mark goes, and "off in this
application" (a rule of that application; the hand-kept `PlainApps` list below still counts), and "Cài đặt…", which opens the settings
window: the same executable in a helper bundle of its own inside the input method's
(`Contents/Helpers/NgoSenSettings.app`, the input method's identifier plus `.settings`). Under the
input method's own identifier macOS takes the open window for the input method and does not start
the real one: no key is typed anywhere. The window is SwiftUI, stores each change at once in the
input method's preferences and offers to undo it. Its pages, rows and words are the ones of the
Windows window: `crates/macngosen-settings` builds them from the `ngosen-settings` crate of
ngosen/wingosen (pinned by commit) and keeps the rows of settings macOS acts on, named in
`OFFERED`. A setting goes on that list only when the input method follows it. So far: the input
method, w and brackets for ư ơ, one-key finals and onsets, restoring a word that is not Vietnamese, English words first (`PreferEnglish`),
where the tone mark goes, and two spaces for a period and two hyphens for a long dash (not in
a terminal, not in the address bar; the first of the pair must be right before the caret, which
where answers lag is believed only when the answer shows it), on the pages "Gõ chữ", "Gõ nhanh" and "Nâng cao", with "Giới thiệu".
The page "Chuyển mã" converts text between the old charsets and Unicode in the window, with the
shared conversion code; text that is not in the source charset is left as it is. The key that
converts a selection in an application (`ConvertHotkey`, Control+Shift+F9 or Control+Option+F9,
off until chosen) reads and replaces the selection through the client, not the clipboard: where
an application gives no selection to an input method the key does nothing and the log says which
step failed, never the text. The settings window has a main menu so that Command+A, C, V, X and Z
work in its fields. The page "Sao lưu" writes everything
stored to a file and restores one, with the backup code of the Windows window, so a file of Ngó
Sen on Windows or Linux is read too (rules of Windows programs are left out,
and a file with no other rules leaves the ones here alone unless a Mac wrote it) and lists macOS does
not use yet (macros, own words, kept abbreviations) are carried along. Abbreviations (`MacroTable`, a line
each: the abbreviation, a tab, its text) are expanded by the engine when the word ends; the table
is edited under "Gõ tắt" on the page "Gõ nhanh" with the shared code, files of UniKey included, and
handed to the engine when it changes, not at every key. Entries 0.1.13 would drop when it saves
that table (several lines, over 500 characters, a key that starts with `#` or `;`) are kept beside it in
`MacroTemplates` (`templates.rs`: place, key, text with `\n` and `\\`), so a downgrade loses none; one whose
key was taken meanwhile gets a free name. A text of several lines, a template, is written in a sheet of its own
("Soạn mẫu nhiều dòng…") and expanded by the field at a Space (`Field::template`), never by the engine. Only
where a measured application has the focus in a box known to hold several lines (`several.rs`; `LinesBox`
asks role and class names through Accessibility, so all three need the permission): TextEdit, Notes and
Zalo's message box (class `rich-input`). Anywhere else the abbreviation stays as typed, since a terminal would
run each line and a chat box may send the first. Return is never pressed and the clipboard is not used. In Zalo
(26.12.20, measured 28/12/2026) the text goes in at once and the caret stays in its first line; Zalo draws the box
anew some 0.1 s later and puts back a caret moved before that. In between it ends the session, and for up to 90 ms keys reach the
box without the input method, at the old caret. So the keys typed are held by an event tap (`HeldKeys`; made at the first
template, on only around one, at most 1.2 s, nothing kept or logged) until that is seen (`LinesBox.wait`, at most 0.5 s), then
Command+Down is pressed, and the left arrow for the characters that stood after the caret, and the keys held are typed again.
The tap must not be switched off while an event is with it, nor a release be held whose press was not: Zalo then takes the key
for still pressed and drops the next one. A key pressed before the tap was on is with Zalo already and lands in the text, so
the keyboard's own count of keys is compared with the keys that arrived, and the abbreviation stays as typed when one is on its
way (the time stamp of an event tells when it was handed over, not pressed). On a busy machine that is often. An abbreviation
also stays right after the box was emptied, until Zalo has described it. Zalo and Chrome at times call no input method after
a program changed the keyboard (`TISSelectInputSource`), until the next change; Apple's Telex is hit more often than this one. Changed with
Control+Space or in the input menu it never happened (29/12/2026, 58 of 58 right), so a tool that changes it by the call must check that marks come. Shift+Return line by line lost text: the box ends the session at each new
line. Setting the caret through Accessibility reports success and does nothing. An abbreviation with a digit or a symbol
(`a1`, `>=`, `h2o`) is not the engine's, which ends a word at each of them: the field follows
the keys typed since a word start with the shared rule and, at Space or Enter, writes the text
over the keys when they are right before the caret at a word start, which where answers lag is
believed only when the answer shows it. Not in the address bar. In a terminal only Space
writes it (Enter runs the line as typed; measured on macOS 26.7.5: Terminal never hands Enter to an
input method, so an English word right before it stays as shown there) and never where input is hidden: a terminal read in
place goes through the field, one that is not (iTerm2) follows the keys beside the remembered
word and writes only over keys the typing left unchanged. Punctuation ends one whose last key is a letter or a digit (`a1,`), and is written with the text, unless a longer
abbreviation may still come (`h2o.vn`); not in a terminal, and in VS Code not at a closing bracket or quote, which it may step over. The chat
abbreviations the core ships ("ko" for "không", `ChatShorthand`, off by default) are written out
at a word end, and Backspace right after brings the abbreviation back: the shell asks the field
before a plain Backspace erases. Where answers lag the word is one typed here from its start,
and (measured in Chrome) the Backspace erases a character even when the edit took the key: there
the abbreviation is written back with a space and the key goes through to erase it. Not in a
terminal, not in the address bar. Those kept as typed
are counted in `chat-shorthand.tsv` in the input method's Application Support folder, shared
with the settings window, which lists them in a sheet (fifty rows put into the page's form leave
its rows drawn over each other). The capital that starts a
sentence (`AutoCapitalizeAfterPunctuation`) or a line (`CapitalizeLineStart`), both off by default, is an edit that types the
letter as a capital, by the shared rules. Where answers lag (Chromium browsers, VS Code) only the
keys typed tell where a sentence or a line starts, never the start of a field; the capital is
followed as the key typed and written in its place, erasing nothing. Not in a terminal, not in
the address bar. The user's own words
(`DictionaryWords`, used while `EnableDictionary` is on) count as Vietnamese for the engine: never
given back as the keys typed. They are added and removed in a sheet on the page "Nâng cao", checked
by the shared code, and handed to the engine when they change. The word store of the core fixes
mistyped words (`FixTypos`) and adds marks to words typed without them (`GuessDiacritics`), both
off by default; Backspace right after takes the change back. Where answers lag the word is one
typed here from its start, and the take-back lets the key through as for a chat abbreviation.
Not in a terminal, not in the address bar. A space also drops keys typed after a finished word (`dduowjcd`), splits two words typed
as one (`coongty`), without a switch, and puts hỏi and ngã right (`FixMisspellings`, on by default). Only a space
without Shift, only where Backspace right after takes the change back, so not in a terminal, not in the address bar
and not in a word written late (`Behind`). With `FixTypos` a key typed on the wrong side of a space moves back to its word as it is typed (`truowc s`), only where
the field answers at once; an edit that never shows bans the field as any other, and the key is not typed again. Its table (`diacritics.timsen`, 12 MB) and names list are not in this repository:
`tools/build.sh` copies them with their notices from the core's checkout into the bundle. The
store is opened only once a switch is on. While it is, it learns the marked words typed
(`LearnDiacritics`, on by default) into `learned-diacritics` beside the chat abbreviations' file:
words, kept on this machine, never from a field under a password ban. A sentence is learned when
it ends, so the shell tells the field when it is left. The settings window lists the new words learned
in a sheet and forgets one or all of them, with a store of its own opened for the call. A word that starts with `/`
(`SlashRun`: a command, a path) is typed as it is; `RawWordAfterSlash` 0 turns that off and has no row. The text
read tells where the word starts, in a terminal followed by its keys the keys since a space or Enter do. In iTerm2 Enter
brings an English word back (`end_line`), sent with it as one text, since a key that text came of does not reach the shell there. A tap of Control alone
(`LockWordKey`: ctrl, shift or off) keeps the word as it is shown; the input method asks macOS for
modifier events for that, and the shared tap rule decides what a tap is. Where the field is edited in
place and answers at once, further taps at the same place swap the word between its marks and the keys typed
(`lock_tap`: the field is read at the tap, since the word followed is a key behind); elsewhere a tap only keeps it. A tone key typed inside a word the caret was put into (`nh|anh` and `s`) changes
that word's tone and leaves the caret; the same key again takes it back and is typed (`in_word`, with the shared rule). Only in TextEdit and Notes
(28/12/2026): ordinary boxes of Safari, Chrome and Firefox took it, but Monaco in a page wrote the word twice (`nhánhanh`) in all three, and
nothing tells the two apart. The charset typed
(`OutputCharset`: Unicode, TCVN3 or VNI Windows, also per application in its rule) is the
engine's; a terminal is typed in Unicode whatever is stored, so the one set of settings the
process has is switched as keys go to a terminal and back. The input method never uses the network. Once a day
(`UpdateCheck`, on by default, its switch on "Giới thiệu") it starts the settings program with `--check-update`,
which reads GitHub's list of releases without a window and stores the newest version that still has its disk
image (`UpdateLatest`, `UpdateAsked`: this Mac's own, in no backup). A newer one is a line in the menu and on
"Giới thiệu". The rules are in `crates/macngosen-settings/src/update.rs`. The page "Kiểm tra máy" checks
what the input method needs on the Mac: the window gathers the facts, Rust judges and words them
(a fault is counted, a note is not). The input method writes whether it holds the Accessibility
permission to `StatusAccessibility`, since the window is another program. The page saves the
input method's own log lines of the last 15 minutes under the same report it can copy (machine,
settings and counts), neither with typed text. The stored settings go to Rust as lines of name and value at every key, with the rules of single
apps (`AppRules`, a line each in the format of Ngó Sen on Windows, the bundle identifier where
Windows has the program's file name) and the application in front: a rule switches an
application off or gives it an input method of its own. The page "Theo từng app" edits the rules;
"off in this application" in the menu writes one too, and still clears an entry of `PlainApps`.
Applications that show another computer (`REMOTE` in `crates/macngosen-settings`) are off while they have
no rule; any rule of theirs wins. The engine keeps one set of settings for the
process; which names are valid is decided in Rust, the stored choice is compared at every key (so
`defaults write` works too), and a change forgets the word being typed in every field. iTerm2 gives nothing usable to read: there the word is the one remembered from the keys typed,
and a rewrite is erase characters followed by the new tail. Warp takes no rewriting as text: with the permission to control other
applications the old end of the word is removed with Backspace keys pressed for the user and the new
end typed as key events. Alacritty and Rio
do too with one more Backspace, as they let the key that caused the edit through. Ghostty, kitty, WezTerm, Hyper, Tabby and
cmux take erase characters as iTerm2 does and need no permission; Ghostty and kitty drop text that starts with a
control character, so the key itself goes first and is erased too (`dropsLeadingErase`). Hyper and Tabby lose letters when a
machine types 3 ms apart, not at 15 ms (all measured 25-26/12/2026). A terminal says in the log what kept marks out of it
(`terminal: …`). The maintainer's rule (26/12/2026): without the permission every application still types
Vietnamese, underlined where it cannot be direct. So these terminals are composed as marked text then, never while
a shell of theirs hides input or cannot be found. Alacritty and Rio drop the Enter that ends a composed
word unless the marked text is cleared after the commit. In VS Code a word is also composed while it is not known which box
has the focus, and ends the way it began: the suggestion list takes the focus in mid-word. VS Code is asked to describe its
content once, not at every question; asking again restarts its two-second wait (measured 26/12/2026). The one password signal is the application in front holding Secure
Input. It is remembered per application until the application is left, because "show password"
activates a new session. In a terminal the password ban ends with the prompt, and a terminal
read in place is also asked whether it hides input. In iTerm2 a prompt drawn by the program itself
or asked by a remote machine is recognised only with the Accessibility permission: the line up to the caret is read soon after each
key (`TerminalLine`, `Screen` in `macngosen-field`; judged, never kept nor logged). A line that ends in a colon, masks aside, takes
no marks; a line that grew by exactly the letters typed takes them until Enter, whatever another tab hides. Otherwise the
terminals are asked as before. In Safari no answer about the character after the caret is read as the end of the text, and a
password ban ends in an empty field. Chrome and Edge describe the text a step behind the page, and
renew their answers only when a key goes through. There a word is edited only when it was typed
from its start in this session and the answer ends with exactly that word; the first key after a
pause of more than a second never edits. Enter and a key that may move the caret count as such a
pause. A word given back as its keys at the word end (`vieet `) takes its mark after Backspace (`Reopen` in
`macngosen-field`), when the keys then make a Vietnamese word; not in a composed word and not with VNI digits.
An application that shows keys and edits late is followed (`Behind` in `macngosen-field`): keys typed
meanwhile go through as they are, and once the text shows them all their word is written once. A
busy Chrome answers wrongly for a moment (measured on an Intel Mac, 27/12/2026): the newest key stands
before the last letter with the caret where it was, or the keys typed after an edit are there and the
edit is not. Both are waited out; taking such an answer for the text puts an edit in the wrong place.
An application that is behind at every key for more than 40 characters gets no marks until it catches up.
Chromium hands out only 100 UTF-16 units before the caret and nothing when asked for more, so no
question asks for more than `MNF_READ_UTF16`.
Backspace into text that was not typed here, and an answer that does not end with the word
remembered, are followed the same way: the key goes through and the next answer tells whether it
started a word (an address bar emptied and typed into). Enter puts an English word back only when
the answer is fresh and ends with exactly the word typed; the first key after that is not edited
while the edit is unreported (measured in Chrome: one key, and the line typed next has its marks).
In the address bar a suggestion is selected text after the caret, and nothing is edited next to a
selection: the key goes through, and the keys of the word are remembered. Once the suggestion is
gone the word is worked out again from those keys and written once (at the next letter, at the
space or at Enter). Only in the address bar, where no page can change the text between two keys:
it is known by the kind of box (`barNamesNothing`), elsewhere through Accessibility (a text
field under the window's toolbar; roles only; asked when a key has met a selection, never by a
prompt). In a field of a page the word stays as typed. The first Backspace on a suggestion takes the suggestion and no letter: the next answer tells, and the word goes on. Any other Backspace, a pause, a caret that is not where the keys left
it, and a word whose first key was not followed end it. A space typed while the suggestion
is still selected replaces the word and the suggestion in one edit (`delete_after_utf16`); no other
key does, because until then the suggestion may be wanted (`goo` and Enter opens google.com). A word the page cuts in two (the page empties the field in mid-word) is typed without marks. Google Docs shows a stand-in for its text (the caret
stays at 1 whatever is typed). With the Accessibility permission it is typed with pressed keys
(`KeyLine`): the key that causes an edit is taken, Backspaces and F20 are posted, and when F20 comes
back the new text goes in together with the keys that arrived meanwhile. Nothing put on a posted
key reaches an input method (measured: user data, time stamp, modifier bits), and a later key can
overtake a posted one, so only a key nobody types marks the place. The user's own Backspace or Enter
within the some 15 ms of an edit can change places (`tools/keyline`). After a pressed Backspace the
document's caret moves like a field's while edits are still ignored, so the document is known by its
window title and by the focus being inside the page (`DocsPage`; title and roles only). Elsewhere a
stand-in is composed as marked text, with
the browser's underline, and a finished word is not reopened. A Chromium browser is composed
the same way everywhere while the input method has no Accessibility permission (the maintainer's
choice, 25/12/2026): the address bar cannot be told from a page then, and a composed word meets no
suggestion. Not where the bar was
measured to be a box of the browser's own (`barNamesNothing`: Chrome, Edge, Brave, Opera, Helium, 26/12/2026): a page names
`NSTextInputReplacementRange` among the attributes it takes in marked text and the bar does not, so bar and page are both
typed by the usual route, with or without the permission. Vivaldi draws its bar as a page and answers the same in both, so
it stays composed; so does a browser not measured. A word is composed from its start or from one letter typed as it is; every other key is
the usual route's, which also ends a password ban. Enter ends the word as a space does. The key
that ends a composed word is typed by the usual route too, so two spaces and two hyphens work as
elsewhere, and abbreviations are the engine's. The capital that starts a sentence is composed as
the key typed (the field follows the composed letters for it), and the word memory of that route
writes a chat abbreviation out and fixes a mistyped word at the word end; Backspace right after
brings the keys back with an edit in place and goes through. Marks are not guessed on that route:
each composed word is followed alone, and two attempts to keep the sentence gave wrong changes in
Chrome with the real table (not reproduced with the test table), and a word the page throws away in mid-word is typed
again with the next one. `omnibox … --composed` judges it; the missing permission is stood in for
by the fault `no-accessibility`. VS Code takes the Chrome rule with two measured differences: its answer about text after
the caret is wrong and is not asked for, and after an edit it answers with the old text until a
key goes through, so the edit's own result stands in meanwhile. A slow VS Code shows the next key before the edit: keys
are waited for as in Chrome, and only an answer still without the edit after a dozen keys bans the session
(the ban lasts for the whole window: measured, it left every later word plain). VS Code's terminal answers like its editor but takes an edit as added
text, so which box has the focus is asked through Accessibility (the element's class names, on a
thread of its own, from the moment VS Code is in front): the editor is edited; in the terminal the
old end of the word is removed with pressed Backspace keys, one more than in Warp because that
terminal lets the key that caused the edit through; any other box types as it is. Without
the permission the boxes cannot be told apart, and all of VS Code is composed as marked text
(measured 25/12/2026, editor and terminal) by the rules of a terminal, so only Space writes an
abbreviation out and an old charset is put aside: nothing is edited in place there, so chat
abbreviations, fixes, capitals, two spaces and two hyphens do not work, and nothing is composed
while a terminal of VS Code hides input, since marked text would show a password; a prompt drawn
by the program itself is not recognised. A shortcut pressed while a word is marked text is lost
in VS Code, so on every composed route the word is committed as Command or Control goes down. Switching Accessibility on can put VS Code in its screen-reader
mode, where the terminal mirrors the row on screen into its input box and pressed keys get pieces
of that row typed into the line: a terminal box with text after its caret is that mirror and types
as it is. VS Code's setting `"editor.accessibilitySupport": "off"` keeps the ordinary mode. A word
remembered for a terminal is forgotten when the keyboard is switched away, and a word left as
marked text is committed then. The user's list `PlainApps` (bundle identifiers, a trailing `*`
for a beginning) names applications to type in without marks; the rule is in Rust and is applied
before any route is chosen. Firefox is edited in place like Safari but shows an edit some
milliseconds late: a late edit is looked for from 5 ms on and judged at 2 s, since a page may
empty its field in between and a busy machine shows an edit late. Google Docs in Firefox is typed with pressed keys as in Chrome, and composed when the
permission is missing (four runs lost no letter; the first word of a document stays plain). Applications on the same engine as a measured one take its rule without having been measured
themselves: other WebKit browsers Safari's, Firefox's family Firefox's, other Chromium browsers Chrome's, and VS Code's variants
and Cursor VS Code's (the names
follow XKey's lists). An Electron application without a rule of its own
is typed into as Chrome is, unless its bundle holds a terminal (`bundle.rs` in `macngosen-field`; the running
bundle, as Discord's in /Applications only starts another): a plain field gives no answer about the text after
the caret (measured on an Intel Mac, 27/12/2026, in Zalo, Discord and Obsidian's search field, sign-in pages only for the first two). One with a
terminal is left as any unknown application: with either rule its terminal gets one added letter when the focus
comes to it (`dđdaay`), then no marks (measured in VS Code under another identifier), and composing is no way
out, as in VS Code's terminal it lost characters at 90 ms a key on that machine (not at 200 ms, one run). Both
faults are open. The lost characters are xterm.js's: it sends composed text from a timer, and a plain key that comes first,
while the page is busy drawing, cuts the end off (xtermjs/xterm.js#6275 is the open fix; a copy of VS Code patched at
that place was right in 5 of 5 idle runs). Not to be worked around here: nothing an input method can ask shows
that the page has caught up, and the caret it reads stands still while a key is held. With the Accessibility permission nothing is lost there. A key typed before the pressed Backspaces but still waiting reaches the
terminal first and lost its letter to them (`doòg` for `dòng`, 6 of 24 words at 90 ms a key on that machine): `pressed.rs` follows the
line shown and the line wanted, and presses the difference once the pressed keys are back. xterm.js types a
key as it goes down except a space and A to Z, which it leaves to an event that never comes for a key taken here: those are not erased (28/12/2026; until
then a space that changed a word and every capital with a mark took one character too many). Pressed keys carry no modifiers: with Shift still held,
Alacritty lost a character of the text. Measured there: only pressed Backspaces come
back to the input method, no key that types text and no change of modifiers, so the last letter is typed twice and the Backspace that
takes the second one tells that the text is in. A pressed key of several characters is sent by xterm.js from a timer, after the keys that
follow, so each letter has a key of its own. Open: an Enter that comes right after the key with the mark, or while a word is put right,
sends the line as it is, and the rest is typed into the next one. On macOS 27.3 the
permission is granted on the "System & App Protection Override" page. `MACNGOSEN_SIGN_IDENTITY`
names a keychain identity for `tools/build.sh`; with the ad hoc default the permission is lost at
every rebuild. The plan is in the notes repository
(`ke-hoach/2026-12-22-macngosen-kien-truc.md`); stage 1 edits text in place through
InputMethodKit, decisions in Rust, a thin Swift shell.

## Commands

- `tools/check.sh` runs the Rust tests, builds `build/NgoSenDev.app` and verifies the bundle. Run it before a merge.
- `tools/install.sh` and `tools/uninstall.sh` change the input sources of the account they run
  in. Use a separate macOS account or a VM, not the maintainer's own account, unless told to.
- `tools/measure` types through the installed input method into a window it opens itself and
  compares real values: `swift build -c release --package-path tools/measure`, then
  `tools/measure/.build/release/measure` with `terminal <bundle id>` (for VS Code: a new terminal
  in the window that is open, typed into only while its box has the focus, ended afterwards), `field` (a fixture window with
  an ordinary, a password and a read-only field), `web <bundle id>` (a page served to a browser
  on this machine) or `document <bundle id>` (a file of its own opened in a real application; `md.obsidian` gets a profile and a vault of its own) or
  `search` (the Apps panel's search field, or the same panel opened as Spotlight with `--spotlight`;
  never presses Return) or `sheet <bundle id> <address>`
  (an online spreadsheet tab the maintainer keeps for tests: it must be empty, is read back as CSV
  and is left empty) or `docs <bundle id> <address>` (an online document kept for tests: typed at
  its end with a pasted table, read back as text, own typing undone, clipboard restored; `--burst` types about 3 ms apart, `--no-switch` leaves out
  the change of keyboard, which the tool makes by the call and after which Chrome at times sends the input method no more keys) or
  `omnibox <bundle id>` (the address bar: for a Chromium browser a second instance with a profile
  of its own whose traffic all ends in a proxy inside the tool, each case judged, and a case that
  needs a suggestion and met none not concluded. For Safari the user's own bar, only reported: Return is never pressed
  and nothing read is printed but the tool's own spellings and lengths; for Firefox a profile of its own, read by
  copying, Return never pressed), and
  a mode: `marks`, `passive`, `abc`, or `plain` and `switched` (the application on the list of
  those typed in without marks for the whole run, or listed and unlisted in mid-word; both ask the
  log whether the input method was called). `--capitals` with `marks` in `web` and `document`
  switches the capital that starts a sentence on for the run and types its cases; `--pairs` does
  the same for two spaces and two hyphens, `--macros` for abbreviations with a table of its own (also in `terminal`), `--guess` for fixing mistyped words and guessing marks (learning off for the run),
  `--chat` for chat abbreviations (a
  take-back is counted in the user's `chat-shorthand.tsv`: each field takes back abbreviations of
  its own, once, and the file is to be emptied or put back after a run). `--vni` with `marks` in `terminal`, `web` and `document`
  sets the input method to VNI for the run, types VNI cases and puts the stored choice back. `tools/measure/controls/` holds the fault controls and the
  repeated matrix. After a run, also one that stopped, it closes the windows
  the application gained and quits the application if the run started it. It takes over the keyboard while it
  runs, needs Accessibility permission for the program it runs in, and refuses to start while
  another typing tool such as OpenKey is running. It is not part of `tools/check.sh`. Exit 0: all
  cases as expected; 1: a case differs; 3: stopped, nothing can be concluded.
- Core tests on this Mac: `cargo test` in `ngosen/ngosen`'s `bamboo-rs/`, and
  `cargo test -p wingosen-typing` in `ngosen/wingosen`. Both pass on `aarch64-apple-darwin`.
- `RELEASE=1 VERSION=x.y.z tools/build.sh` builds `build/NgoSen.app`, what users install: the
  identifier `io.github.ngosen.inputmethod.NgoSen` (chosen by the maintainer on 24/12/2026),
  both architectures, the application icon made from `app/Resources/AppIcon-source.png`, signed ad
  hoc, or with the hardened runtime by the Developer ID `MACNGOSEN_RELEASE_IDENTITY` names. It
  never takes `MACNGOSEN_SIGN_IDENTITY`: a development certificate is named after an Apple ID,
  which every downloaded copy would show; `tools/check.sh` refuses such a release, and one whose
  executable names the builder's home folder (the build remaps those paths). `RELEASE=1 VERSION=x.y.z
  tools/check.sh` runs the bundle checks on it. `VERSION=x.y.z tools/package.sh` makes
  `build/NgoSen-x.y.z.pkg`, which installs the bundle into `/Library/Input Methods`, and
  `build/NgoSen-x.y.z.dmg`, the download: that installer and `tools/release/DOC-TRUOC.txt`. Both carry
  the application icon. The menu bar icon, `app/Resources/MenuIcon.tiff`, is drawn by
  `tools/make-icon.swift` from the shape of the logo. The
  first releases are not notarized (the maintainer's choice, 24/12/2026), so the text tells how to
  allow the installer in System Settings. It signs with
  `MACNGOSEN_INSTALLER_IDENTITY` and notarizes with the keychain profile `MACNGOSEN_NOTARY_PROFILE`
  only when they are set. `sudo RELEASE=1 tools/uninstall.sh` removes that install and the
  installer's record, and leaves the user's settings. The installer was run on the maintainer's Mac
(25/12/2026) and, for 0.1.13, in the Intel macOS 26 VM (27/12/2026), with `installer` and not by double-clicking. Programs of macOS that were
  running before an install keep what they knew (found 25/12/2026, each step confirmed on that
  Mac without a logout): the Keyboard pane and the input menu each read a per-user cache of input
  sources (`com.apple.IntlDataCache.le*` under the user's cache folder, one per program), and the
  launcher does not start the new input method, so a source chosen types as it is. The system-wide list
  in `/System/Library/Caches` is renewed by root only, or at the next login. The installer's script
  (`tools/release/postinstall`) therefore ends the old process, registers as root and as the user,
  removes the user's caches and starts the input method, then does it again once the receipt is
  written: installing 0.1.2 over 0.1.1, one early pass left the source unlisted and the old
  process serving. The order follows Squirrel's and other projects' installers. A program that was already running keeps
  its list in memory until it starts again: the Apps panel ("Siri AI") crashed in Apple's code
  each time the keyboard was switched to the new source, until its next start. So the
  instructions tell the user to log out after installing. That
  script has not been run from a package yet. Unregistering another copy of the same bundle
  identifier with `lsregister -u` drops the installed one from the list: do not on a Mac that has
  the release installed. Switching the source on by program does nothing on macOS 27.3, so the
  user adds it. Nothing has been signed with a
  Developer ID or notarized: this Mac has a development certificate only.
- Rust comes from Homebrew's `rustup` (keg-only): `/opt/homebrew/opt/rustup/bin` must be on `PATH`.
- `UNIVERSAL=1 tools/build.sh` builds for Intel too and joins the two; it needs the
  `aarch64-apple-darwin` and `x86_64-apple-darwin` targets. The Intel half cannot
  run on this Mac, which has no Rosetta; it was typed with in a macOS 26 VM on an Intel host
  (27/12/2026).

## Boundaries

- The typing engine is not written here. It is `ngosen-bamboo` from `ngosen/ngosen`, pinned by
  commit and shared with Ngó Sen on Linux, Windows and Android. Core changes go there, not into a
  copy here.
- Decisions that do not need macOS stay in a crate with no macOS imports, testable with
  `cargo test` on Linux.

## Tripwires

- Never log typed text or keys. An input method sees passwords; logs record events, not text.
  The one file that holds typed words is `learned-diacritics`, a feature the user can switch off.
- The bundle identifier of the release, `io.github.ngosen.inputmethod.NgoSen`, is permanent once
  users install it: changing it is a maintainer decision. `tools/check.sh` holds it.
- Signing keys, certificates and notarization credentials never enter the repository.

## Workflow

- Branch `main`; changes go through pull requests.
- Feature work starts from a plan the maintainer approved.
- Conventional Commits, English, no AI trailer in commit messages. PR descriptions and issue/PR
  comments end with the line `Assisted-by: AI`.
- Code comments are short and say why.
- User-facing strings are Vietnamese.

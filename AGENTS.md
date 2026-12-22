# macngosen — agent notes

Delta on top of the workspace `AGENTS.md`. macOS input method for Ngó Sen.

## Status

No code yet. The architecture (how keys reach the input method, which language holds the macOS
layer, how the app is packaged) is decided in a plan the maintainer approves; nothing here
assumes an answer.

## Commands

- Core tests on this Mac: `cargo test` in `ngosen/ngosen`'s `bamboo-rs/`, and
  `cargo test -p wingosen-typing` in `ngosen/wingosen`. Both pass on `aarch64-apple-darwin`.
- Rust comes from Homebrew's `rustup` (keg-only): `/opt/homebrew/opt/rustup/bin` must be on `PATH`.
- A universal build needs the `aarch64-apple-darwin` and `x86_64-apple-darwin` targets.

## Boundaries

- The typing engine is not written here. It is `ngosen-bamboo` from `ngosen/ngosen`, pinned by
  commit and shared with Ngó Sen on Linux, Windows and Android. Core changes go there, not into a
  copy here.
- Decisions that do not need macOS stay in a crate with no macOS imports, testable with
  `cargo test` on Linux.

## Tripwires

- Never log typed text or keys. An input method sees passwords; logs record events, not text.
- The bundle identifier is permanent once users install a release: choosing it is a maintainer
  decision.
- Signing keys, certificates and notarization credentials never enter the repository.

## Workflow

- Branch `main`; changes go through pull requests.
- Feature work starts from a plan the maintainer approved.
- Conventional Commits, English, no AI trailer in commit messages. PR descriptions and issue/PR
  comments end with the line `Assisted-by: AI`.
- Code comments are short and say why.
- User-facing strings are Vietnamese.

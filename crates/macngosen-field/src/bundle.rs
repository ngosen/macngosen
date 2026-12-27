//! What an application the input method has no rule for is built on, from the files of its bundle.
//!
//! Measured in Zalo, Discord, Antigravity and Obsidian: a plain field of an Electron application
//! answers as Chrome's does, with nothing when there is no text after the caret. A terminal drawn
//! in such an application answers alike, but takes an edit as added text (measured in VS Code).
//! Nothing it answers tells the two apart, so the bundle is searched for a terminal. An application
//! that has one is left as any unknown application: composing its words instead lost characters in
//! VS Code's terminal on a slow machine (measured), and a mark missing is better than a letter.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

/// The class of the box xterm.js types into.
const TERMINAL: &[u8] = b"xterm-helper-textarea";
/// The native parts of node-pty, which starts the shell of a terminal.
const SHELLS: [&str; 3] = ["pty.node", "spawn-helper", "node-pty"];
const CHUNK: usize = 1 << 20;

pub fn is_electron(app: &Path) -> bool {
    app.join("Contents/Frameworks/Electron Framework.framework").exists()
}

/// Whether every field of the application is typed into by the rules of Chrome. Reads through the
/// bundle, which can take seconds: not for the thread that handles keys.
pub fn types_like_chrome(app: &Path) -> bool {
    // What cannot be read may hold a terminal.
    is_electron(app) && matches!(has_terminal(&app.join("Contents/Resources")), Ok(false))
}

fn has_terminal(folder: &Path) -> io::Result<bool> {
    let mut folders = vec![folder.to_owned()];
    let mut code = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name();
            if SHELLS.iter().any(|shell| name == *shell) {
                return Ok(true);
            }
            // A link is not followed: it leads back into the bundle or out of it.
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() && Path::new(&name).extension().is_some_and(|e| e == "asar" || e == "js") {
                code.push(entry.path());
            }
        }
    }
    for path in code {
        if holds(File::open(path)?, TERMINAL)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn holds(mut file: impl Read, what: &[u8]) -> io::Result<bool> {
    let mut buffer = vec![0; CHUNK + what.len()];
    // The end of the last chunk, which may hold the start of `what`.
    let mut kept = 0;
    loop {
        let read = match file.read(&mut buffer[kept..]) {
            Ok(0) => return Ok(false),
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let filled = kept + read;
        if buffer[..filled].windows(what.len()).any(|w| w == what) {
            return Ok(true);
        }
        let from = filled.saturating_sub(what.len() - 1);
        buffer.copy_within(from..filled, 0);
        kept = filled - from;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct App(PathBuf);

    impl App {
        fn new(name: &str, framework: bool) -> Self {
            let app = std::env::temp_dir().join(format!("ngosen-{}-{name}.app", std::process::id()));
            let _ = fs::remove_dir_all(&app);
            fs::create_dir_all(app.join("Contents/Resources")).unwrap();
            if framework {
                fs::create_dir_all(app.join("Contents/Frameworks/Electron Framework.framework")).unwrap();
            }
            Self(app)
        }

        fn with(self, name: &str, content: &[u8]) -> Self {
            let path = self.0.join("Contents/Resources").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
            self
        }
    }

    impl Drop for App {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_application_without_the_framework_is_not_like_chrome() {
        let app = App::new("native", false).with("app.asar", TERMINAL);
        assert!(!types_like_chrome(&app.0));
        assert!(!types_like_chrome(Path::new("/nowhere.app")));
    }

    #[test]
    fn one_without_a_terminal_is_like_chrome() {
        let app = App::new("chat", true).with("app.asar", b"textarea xterm").with("unpacked/a.node", b"");
        assert!(types_like_chrome(&app.0));
    }

    #[test]
    fn one_that_starts_shells_is_not() {
        let app = App::new("shells", true).with("app.asar.unpacked/node_modules/x/pty.node", b"");
        assert!(!types_like_chrome(&app.0));
    }

    #[test]
    fn one_that_draws_a_terminal_is_not() {
        let packed = App::new("packed", true).with("app.asar", &[b"class=", TERMINAL, b";"].concat());
        assert!(!types_like_chrome(&packed.0));
        let loose = App::new("loose", true).with("app/out/main.js", TERMINAL);
        assert!(!types_like_chrome(&loose.0));
    }

    #[test]
    fn one_that_cannot_be_read_is_not() {
        let app = App::new("unread", true);
        fs::remove_dir(app.0.join("Contents/Resources")).unwrap();
        assert!(!types_like_chrome(&app.0));
    }

    #[test]
    fn a_name_across_two_reads_is_found() {
        for start in [CHUNK - 3, CHUNK, CHUNK + TERMINAL.len() - 1, 2 * CHUNK - 5] {
            let content = [vec![b'x'; start], TERMINAL.to_vec(), vec![b'x'; 9]].concat();
            assert!(holds(&content[..], TERMINAL).unwrap(), "{start}");
        }
        assert!(!holds(&TERMINAL[1..], TERMINAL).unwrap());
    }
}

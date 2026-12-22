//! Asks the terminal devices of this user whether one hides typed input, as
//! at a password prompt. A terminal shows nothing there, so an input method
//! rewriting what it remembers would change a password unseen.

use crate::Answer;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Whether the terminal at `path` hides typed input, `None` when it is not a
/// terminal of this user or cannot be asked.
pub fn hides_input(path: &Path) -> Option<bool> {
    let c = CString::new(path.as_os_str().as_bytes()).ok()?;
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::stat(c.as_ptr(), &mut st) != 0 || st.st_uid != libc::getuid() || st.st_mode & libc::S_IFMT != libc::S_IFCHR {
            return None;
        }
        // Without O_NOCTTY the open could make another session's terminal
        // the controlling one of the input method.
        let fd = libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NOCTTY | libc::O_NONBLOCK | libc::O_CLOEXEC);
        if fd < 0 {
            return None;
        }
        let mut mode: libc::termios = std::mem::zeroed();
        let read = libc::tcgetattr(fd, &mut mode) == 0;
        libc::close(fd);
        read.then(|| mode.c_lflag & libc::ECHO == 0 && mode.c_lflag & (libc::ICANON | libc::ECHONL) != 0)
    }
}

/// Whether any terminal of this user hides typed input. `Unknown` when the
/// devices cannot be listed.
pub fn any_hides_input() -> Answer {
    // Pseudo-terminals are /dev/ttysNNN on macOS and /dev/pts/N on Linux.
    let (dir, prefix) = if cfg!(target_os = "macos") { ("/dev", "ttys") } else { ("/dev/pts", "") };
    let Ok(entries) = std::fs::read_dir(dir) else { return Answer::Unknown };
    for entry in entries.flatten() {
        if entry.file_name().as_bytes().starts_with(prefix.as_bytes()) && hides_input(&entry.path()) == Some(true) {
            return Answer::Yes;
        }
    }
    Answer::No
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;
    use std::path::PathBuf;

    /// A pseudo-terminal of our own: (master, slave, path of the slave).
    fn pty() -> (i32, i32, PathBuf) {
        unsafe {
            let (mut master, mut slave) = (0, 0);
            assert_eq!(libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()), 0);
            let name = CStr::from_ptr(libc::ttyname(slave)).to_str().unwrap().to_owned();
            (master, slave, PathBuf::from(name))
        }
    }

    fn set_echo(fd: i32, on: bool) {
        unsafe {
            let mut mode: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(fd, &mut mode), 0);
            if on { mode.c_lflag |= libc::ECHO } else { mode.c_lflag &= !libc::ECHO }
            mode.c_lflag |= libc::ICANON;
            assert_eq!(libc::tcsetattr(fd, libc::TCSANOW, &mode), 0);
        }
    }

    #[test]
    fn sees_a_terminal_turn_echo_off_and_on() {
        let (master, slave, path) = pty();
        set_echo(slave, true);
        assert_eq!(hides_input(&path), Some(false));
        set_echo(slave, false);
        assert_eq!(hides_input(&path), Some(true));
        assert_eq!(any_hides_input(), Answer::Yes);
        set_echo(slave, true);
        assert_eq!(hides_input(&path), Some(false));
        unsafe {
            libc::close(slave);
            libc::close(master);
        }
    }

    #[test]
    fn a_line_editor_in_raw_mode_does_not_count_as_hiding() {
        // A shell prompt: no echo by the terminal, no canonical mode either.
        let (master, slave, path) = pty();
        unsafe {
            let mut mode: libc::termios = std::mem::zeroed();
            libc::tcgetattr(slave, &mut mode);
            mode.c_lflag &= !(libc::ECHO | libc::ICANON | libc::ECHONL);
            libc::tcsetattr(slave, libc::TCSANOW, &mode);
        }
        assert_eq!(hides_input(&path), Some(false));
        unsafe {
            libc::close(slave);
            libc::close(master);
        }
    }

    #[test]
    fn what_is_not_a_terminal_cannot_be_asked() {
        assert_eq!(hides_input(Path::new("/dev/null")), None);
        assert_eq!(hides_input(Path::new("/no/such/terminal")), None);
    }
}

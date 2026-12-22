//! Asks the terminal devices of this user whether one hides typed input, as
//! at a password prompt. A terminal shows nothing there, so an input method
//! rewriting what it remembers would change a password unseen.

use crate::Answer;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// What one device says about hiding typed input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// Not a terminal of this user: another user's, a free slot, or gone.
    NotOurs,
    Shows,
    Hides,
    /// A terminal of this user that would not answer.
    Unreadable,
}

/// Asks the terminal at `path` whether it hides typed input.
pub fn probe(path: &Path) -> Probe {
    let Ok(c) = CString::new(path.as_os_str().as_bytes()) else { return Probe::NotOurs };
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::stat(c.as_ptr(), &mut st) != 0 || st.st_uid != libc::getuid() || st.st_mode & libc::S_IFMT != libc::S_IFCHR {
            return Probe::NotOurs;
        }
        // Without O_NOCTTY the open could make another session's terminal
        // the controlling one of the input method.
        let fd = libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NOCTTY | libc::O_NONBLOCK | libc::O_CLOEXEC);
        if fd < 0 {
            // A terminal that closed between the listing and here is no
            // longer ours; any other refusal leaves a prompt unaccounted for.
            let gone = std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOENT);
            return if gone { Probe::NotOurs } else { Probe::Unreadable };
        }
        let mut mode: libc::termios = std::mem::zeroed();
        let read = libc::tcgetattr(fd, &mut mode) == 0;
        libc::close(fd);
        if !read {
            return Probe::Unreadable;
        }
        if mode.c_lflag & libc::ECHO == 0 && mode.c_lflag & (libc::ICANON | libc::ECHONL) != 0 {
            Probe::Hides
        } else {
            Probe::Shows
        }
    }
}

/// One answer for all devices: hidden input anywhere wins, and a terminal
/// that would not answer leaves the question open.
pub fn verdict(probes: impl IntoIterator<Item = Probe>) -> Answer {
    let mut answer = Answer::No;
    for probe in probes {
        match probe {
            Probe::Hides => return Answer::Yes,
            Probe::Unreadable => answer = Answer::Unknown,
            Probe::Shows | Probe::NotOurs => {}
        }
    }
    answer
}

fn probes() -> Option<impl Iterator<Item = Probe>> {
    // Pseudo-terminals are /dev/ttysNNN on macOS and /dev/pts/N on Linux.
    let (dir, prefix) = if cfg!(target_os = "macos") { ("/dev", "ttys") } else { ("/dev/pts", "") };
    let entries = std::fs::read_dir(dir).ok()?;
    Some(entries.map(move |entry| match entry {
        Ok(entry) if entry.file_name().as_bytes().starts_with(prefix.as_bytes()) => probe(&entry.path()),
        Ok(_) => Probe::NotOurs,
        Err(_) => Probe::Unreadable,
    }))
}

/// Whether any terminal of this user hides typed input. `Unknown` when the
/// devices cannot be listed or one of them would not answer.
pub fn any_hides_input() -> Answer {
    probes().map_or(Answer::Unknown, verdict)
}

/// How many devices gave each answer, for diagnostics: not ours, shows,
/// hides, unreadable. `None` when the devices cannot be listed.
pub fn census() -> Option<[u32; 4]> {
    let mut counts = [0; 4];
    for probe in probes()? {
        counts[probe as usize] += 1;
    }
    Some(counts)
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
        assert_eq!(probe(&path), Probe::Shows);
        set_echo(slave, false);
        assert_eq!(probe(&path), Probe::Hides);
        assert_eq!(any_hides_input(), Answer::Yes);
        set_echo(slave, true);
        assert_eq!(probe(&path), Probe::Shows);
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
        assert_eq!(probe(&path), Probe::Shows);
        unsafe {
            libc::close(slave);
            libc::close(master);
        }
    }

    #[test]
    fn what_is_not_a_terminal_of_this_user_is_left_out() {
        assert_eq!(probe(Path::new("/dev/null")), Probe::NotOurs);
        assert_eq!(probe(Path::new("/no/such/terminal")), Probe::NotOurs);
    }

    #[test]
    fn a_terminal_of_ours_that_will_not_open_is_unreadable() {
        let (master, slave, path) = pty();
        let c = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        unsafe { assert_eq!(libc::chmod(c.as_ptr(), 0), 0) };
        assert_eq!(probe(&path), Probe::Unreadable);
        unsafe {
            libc::close(slave);
            libc::close(master);
        }
    }

    #[test]
    fn an_unreadable_terminal_leaves_the_question_open() {
        use Probe::*;
        assert_eq!(verdict([Shows, NotOurs]), Answer::No);
        assert_eq!(verdict([Shows, Unreadable, Shows]), Answer::Unknown);
        assert_eq!(verdict([Unreadable, Hides]), Answer::Yes);
        assert_eq!(verdict([]), Answer::No);
    }
}

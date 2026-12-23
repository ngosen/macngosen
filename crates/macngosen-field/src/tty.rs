//! Asks terminal devices whether one hides typed input, as at a password
//! prompt. A terminal shows nothing there, so an input method rewriting what
//! it remembers would change a password unseen. Only the terminals held by
//! the application being typed into are asked: build tools and agents of
//! other sessions keep terminals in the same mode for hours.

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

/// The numbers of the pseudo-terminals whose controlling end `pid` holds
/// open. `None` when its open files cannot be listed.
#[cfg(target_os = "macos")]
pub fn held_by(pid: i32) -> Option<Vec<u32>> {
    // Not in the libc crate: <sys/proc_info.h>.
    const PROC_PIDFDVNODEINFO: libc::c_int = 1;
    #[repr(C)]
    struct FileInfo {
        open_flags: u32,
        status: u32,
        offset: i64,
        kind: i32,
        guard_flags: u32,
    }
    #[repr(C)]
    struct VnodeFdInfo {
        file: FileInfo,
        stat: libc::vinfo_stat,
        kind: i32,
        pad: i32,
        fsid: [i32; 2],
    }
    unsafe {
        let mut ptmx: libc::stat = std::mem::zeroed();
        if libc::stat(c"/dev/ptmx".as_ptr(), &mut ptmx) != 0 {
            return None;
        }
        let each = size_of::<libc::proc_fdinfo>() as libc::c_int;
        let need = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0);
        if need <= 0 {
            return None;
        }
        // Room for files opened between the two calls.
        let mut fds: Vec<libc::proc_fdinfo> = Vec::with_capacity((need / each) as usize + 16);
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), fds.capacity() as libc::c_int * each);
        if got <= 0 {
            return None;
        }
        fds.set_len((got / each) as usize);
        let mut held = Vec::new();
        for fd in fds.iter().filter(|fd| fd.proc_fdtype == libc::PROX_FDTYPE_VNODE as u32) {
            let mut info: VnodeFdInfo = std::mem::zeroed();
            let size = size_of::<VnodeFdInfo>() as libc::c_int;
            if libc::proc_pidfdinfo(pid, fd.proc_fd, PROC_PIDFDVNODEINFO, (&raw mut info).cast(), size) != size {
                // Closed meanwhile, or not a file with a path.
                continue;
            }
            let rdev = info.stat.vst_rdev as libc::dev_t;
            if info.stat.vst_mode & libc::S_IFMT == libc::S_IFCHR && libc::major(rdev) == libc::major(ptmx.st_rdev) {
                held.push(libc::minor(rdev) as u32);
            }
        }
        Some(held)
    }
}

#[cfg(not(target_os = "macos"))]
pub fn held_by(_pid: i32) -> Option<Vec<u32>> {
    None
}

/// The device of pseudo-terminal `number`, the end a shell reads from.
fn device(number: u32) -> std::path::PathBuf {
    if cfg!(target_os = "macos") { format!("/dev/ttys{number:03}") } else { format!("/dev/pts/{number}") }.into()
}

/// Whether one of the given pseudo-terminals hides typed input.
pub fn hides_among(numbers: &[u32]) -> Answer {
    verdict(numbers.iter().map(|&number| probe(&device(number))))
}

/// Whether a terminal held by application `pid` hides typed input. `Unknown`
/// when its terminals cannot be found: an application that keeps them in
/// another process gets no rewriting.
pub fn app_hides_input(pid: i32) -> Answer {
    match held_by(pid) {
        Some(held) if !held.is_empty() => hides_among(&held),
        _ => Answer::Unknown,
    }
}

/// The process that holds the terminals of application `pid`: the
/// application itself, or the first helper below it that holds any. VS Code
/// keeps its terminals in a helper.
#[cfg(target_os = "macos")]
pub fn holder(pid: i32) -> Option<i32> {
    let holds = |pid: i32| held_by(pid).is_some_and(|held| !held.is_empty());
    if holds(pid) {
        return Some(pid);
    }
    let children = |pid: i32| -> Vec<i32> {
        let mut pids = vec![0 as libc::pid_t; 1024];
        // Returns how many were written.
        let got = unsafe { libc::proc_listchildpids(pid, pids.as_mut_ptr().cast(), (pids.len() * size_of::<libc::pid_t>()) as libc::c_int) };
        pids.truncate(got.max(0) as usize);
        pids
    };
    let first = children(pid);
    first.iter().copied().find(|&child| holds(child)).or_else(|| first.iter().flat_map(|&child| children(child)).find(|&grandchild| holds(grandchild)))
}

#[cfg(not(target_os = "macos"))]
pub fn holder(_pid: i32) -> Option<i32> {
    None
}

/// How many of the terminals held by `pid` gave each answer, for
/// diagnostics: not ours, shows, hides, unreadable.
pub fn census(pid: i32) -> Option<[u32; 4]> {
    let mut counts = [0; 4];
    for number in held_by(pid)? {
        counts[probe(&device(number)) as usize] += 1;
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
            // The name comes back in our own buffer: ttyname() shares one
            // between threads and tests run in parallel.
            let mut name = [0 as libc::c_char; 128];
            assert_eq!(libc::openpty(&mut master, &mut slave, name.as_mut_ptr(), std::ptr::null_mut(), std::ptr::null_mut()), 0);
            let name = CStr::from_ptr(name.as_ptr()).to_str().unwrap().to_owned();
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
    #[cfg(target_os = "macos")]
    fn a_process_that_holds_a_terminal_is_its_own_holder() {
        let (master, slave, _) = pty();
        assert_eq!(holder(std::process::id() as i32), Some(std::process::id() as i32));
        unsafe {
            libc::close(slave);
            libc::close(master);
        }
    }

    #[test]
    fn sees_a_terminal_turn_echo_off_and_on() {
        let (master, slave, path) = pty();
        set_echo(slave, true);
        assert_eq!(probe(&path), Probe::Shows);
        set_echo(slave, false);
        assert_eq!(probe(&path), Probe::Hides);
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

    fn number(path: &Path) -> u32 {
        path.to_str().unwrap().trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap()
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn only_the_terminals_an_application_holds_are_asked() {
        let (master_a, slave_a, hiding) = pty();
        let (master_b, slave_b, showing) = pty();
        set_echo(slave_a, false);
        set_echo(slave_b, true);
        let held = held_by(std::process::id() as i32).unwrap();
        assert!(held.contains(&number(&hiding)) && held.contains(&number(&showing)), "{held:?}");
        // A hidden prompt in a terminal that is not asked changes nothing.
        assert_eq!(hides_among(&[number(&showing)]), Answer::No);
        assert_eq!(hides_among(&[number(&showing), number(&hiding)]), Answer::Yes);
        assert_eq!(app_hides_input(std::process::id() as i32), Answer::Yes);
        unsafe {
            for fd in [slave_a, master_a, slave_b, master_b] {
                libc::close(fd);
            }
        }
    }

    #[test]
    fn an_application_whose_terminals_cannot_be_found_is_unknown() {
        // No such process.
        assert_eq!(app_hides_input(0x3fff_fff0), Answer::Unknown);
        assert_eq!(app_hides_input(0), Answer::Unknown);
    }
}

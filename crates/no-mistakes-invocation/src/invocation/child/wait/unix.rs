use std::io;
use std::process::{Child, ExitStatus};
use std::sync::mpsc;
use std::time::Duration;

/// Wait up to `limit` for the child to exit.
///
/// Uses no signal handler: a host such as Node replaces the `SIGCHLD` handler
/// of its process, so a wait that relies on one never wakes. A thread blocks in
/// `waitid` instead. `WNOWAIT` leaves the child for `Child` to reap, so the pid
/// stays valid for the process-group kill until then.
pub(in crate::invocation::child) fn wait_for(
    child: &mut Child,
    limit: Duration,
) -> io::Result<Option<ExitStatus>> {
    if let Some(status) = child.try_wait()? {
        return Ok(Some(status));
    }
    observe_for(child, limit)?;
    child.try_wait()
}

pub(super) fn observe_for(child: &mut Child, limit: Duration) -> io::Result<Option<()>> {
    wait_watching(child, limit, block_until_exit)
}

pub(super) fn wait_watching(
    child: &mut Child,
    limit: Duration,
    watch: fn(u32) -> io::Result<()>,
) -> io::Result<Option<()>> {
    let (sender, receiver) = mpsc::channel();
    let pid = child.id();
    // Past the limit the thread stays blocked until the caller kills the child.
    std::thread::Builder::new()
        .name("nm-child-wait".to_string())
        .spawn(move || {
            let _ = sender.send(watch(pid));
        })?;
    match receiver.recv_timeout(limit) {
        Ok(result) => result.map(Some),
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(io::Error::other("child watcher stopped")),
    }
}

pub(super) fn block_until_exit(pid: u32) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    if super::discards_status()? {
        return watch_discarded_exit(pid);
    }
    observe(pid, 0)
}

pub(super) fn observe(pid: u32, flags: libc::c_int) -> io::Result<()> {
    loop {
        // SAFETY: an all-zero `siginfo_t` is a valid value for `waitid` to overwrite.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is live, writable storage for the duration of the call.
        let status = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOWAIT | flags,
            )
        };
        if status == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

// Darwin wakes a parent waiting for an auto-reaped child only when its
// last child exits. Our group leader must stay alive through cleanup, so
// observe the command itself. Its exit status is unavailable in this mode.
#[cfg(target_os = "macos")]
fn watch_discarded_exit(pid: u32) -> io::Result<()> {
    use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
    let queue = Kqueue::new()?;
    let change = KEvent::new(
        pid as usize,
        EventFilter::EVFILT_PROC,
        EvFlags::EV_ADD | EvFlags::EV_ONESHOT,
        FilterFlag::NOTE_EXIT,
        0,
        0,
    );
    // Register once. Without an event buffer, registration errors are
    // returned directly, including a command that has already disappeared.
    match queue.kevent(&[change], &mut [], None) {
        Err(nix::errno::Errno::ESRCH) => {}
        Err(error) => return Err(error.into()),
        Ok(_) => {
            let mut events = [change];
            loop {
                match queue.kevent(&[], &mut events, None) {
                    Err(nix::errno::Errno::EINTR) => continue,
                    Err(error) => return Err(error.into()),
                    Ok(_) => break,
                }
            }
        }
    }
    Err(io::Error::from_raw_os_error(libc::ECHILD))
}

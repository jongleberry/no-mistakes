use crate::invocation::deadline::remaining_timeout;
use std::io;
use std::process::Child;
use std::time::Duration;

#[cfg(unix)]
#[path = "wait/unix.rs"]
mod unix;
#[cfg(unix)]
pub(super) use unix::wait_for;

#[cfg(unix)]
pub(super) fn discards_status() -> io::Result<bool> {
    // SAFETY: a null action only queries the disposition into writable storage.
    unsafe {
        let mut action = std::mem::zeroed::<libc::sigaction>();
        if libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut action) == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(action.sa_sigaction == libc::SIG_IGN || action.sa_flags & libc::SA_NOCLDWAIT != 0)
    }
}

/// A host ignoring SIGCHLD can cause the kernel to discard the child
/// without a wait. Never target a group known to have lost its leader.
#[cfg(unix)]
pub(super) fn owns_leader(pid: i32) -> bool {
    unix::observe(pid as u32, libc::WNOHANG).is_ok()
}

#[cfg(windows)]
#[path = "wait/windows.rs"]
mod windows;
#[cfg(windows)]
pub(super) use windows::wait_for;

/// Observe exit without releasing the Unix group number. Callers must
/// unregister the tree after their last possible signal, then reap the child.
#[cfg(unix)]
pub(super) fn wait_until_deadline(child: &mut Child) -> io::Result<()> {
    wait_until_deadline_with(child, remaining_timeout, unix::observe_for, |child| {
        unix::block_until_exit(child.id())
    })
}

#[cfg(windows)]
pub(super) fn wait_until_deadline(child: &mut Child) -> io::Result<()> {
    wait_until_deadline_with(child, remaining_timeout, wait_for, Child::wait).map(drop)
}

pub(super) fn wait_until_deadline_with<C, T>(
    child: &mut C,
    mut remaining: impl FnMut() -> io::Result<Option<Duration>>,
    mut wait_for: impl FnMut(&mut C, Duration) -> io::Result<Option<T>>,
    mut wait_unbounded: impl FnMut(&mut C) -> io::Result<T>,
) -> io::Result<T> {
    loop {
        match remaining()? {
            Some(left) => {
                if let Some(status) = wait_for(child, left)? {
                    return Ok(status);
                }
            }
            None => return wait_unbounded(child),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "wait/tests.rs"]
mod tests;

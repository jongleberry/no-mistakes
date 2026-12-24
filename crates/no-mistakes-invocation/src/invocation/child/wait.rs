use crate::invocation::deadline::remaining_timeout;
use std::io;
use std::process::{Child, ExitStatus};
use std::time::Duration;

#[cfg(unix)]
#[path = "wait/unix.rs"]
mod unix;
#[cfg(unix)]
pub(super) use unix::wait_for;

#[cfg(windows)]
#[path = "wait/windows.rs"]
mod windows;
#[cfg(windows)]
pub(super) use windows::wait_for;

pub(super) fn wait_until_deadline(child: &mut Child) -> io::Result<ExitStatus> {
    wait_until_deadline_with(child, remaining_timeout, wait_for, Child::wait)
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

use crate::invocation::deadline::remaining_timeout;
use std::io;
use std::process::{Child, ExitStatus};
use std::time::Duration;
use wait_timeout::ChildExt;

// `wait-timeout` 0.2.1 truncates sub-millisecond remainders to whole
// milliseconds before calling `poll` / `WaitForSingleObject`, so a wait can
// return `Ok(None)` up to 1 ms before the deadline. Adding 1 ms guarantees the
// truncated timeout reaches at least `left`, and the loop still re-checks the
// real deadline if the OS wakes early.
const WAIT_TIMEOUT_ROUNDING_PAD: Duration = Duration::from_millis(1);

pub(super) fn wait_until_deadline(child: &mut Child) -> io::Result<ExitStatus> {
    wait_until_deadline_with(
        child,
        remaining_timeout,
        |child, left| child.wait_timeout(wait_duration(left)),
        Child::wait,
    )
}

fn wait_duration(left: Duration) -> Duration {
    left.saturating_add(WAIT_TIMEOUT_ROUNDING_PAD)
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

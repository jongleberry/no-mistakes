use std::io;
use std::process::{Child, ExitStatus};
use std::time::Duration;
use wait_timeout::ChildExt;

// `wait-timeout` 0.2.1 truncates sub-millisecond remainders to whole
// milliseconds before calling `WaitForSingleObject`, so a wait can return
// `Ok(None)` up to 1 ms early. Adding 1 ms guarantees the truncated timeout
// reaches at least `limit`; the deadline loop still re-checks the real deadline.
const ROUNDING_PAD: Duration = Duration::from_millis(1);

/// Wait up to `limit` for the child to exit. Windows waits on the process
/// handle, so no signal handler is involved.
pub(in crate::invocation::child) fn wait_for(
    child: &mut Child,
    limit: Duration,
) -> io::Result<Option<ExitStatus>> {
    child.wait_timeout(wait_duration(limit))
}

pub(super) fn wait_duration(limit: Duration) -> Duration {
    limit.saturating_add(ROUNDING_PAD)
}

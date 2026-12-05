//! Process CPU time and peak resident set size sampling.

use std::time::Duration;

/// Process CPU time and high-water resident set size in KiB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessUsage {
    pub user: Duration,
    pub sys: Duration,
    pub peak_rss_kib: u64,
}

/// Sample process user/system CPU time and peak resident set size in KiB.
#[cfg(unix)]
pub fn sample_process_usage() -> Option<ProcessUsage> {
    // SAFETY: rusage contains only integer fields and integer-only time values.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: usage is initialized writable storage for RUSAGE_SELF.
    let status = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    from_sample(status, &usage, cfg!(target_os = "macos"))
}

/// Sample process user/system CPU time and peak resident set size in KiB.
#[cfg(not(unix))]
pub fn sample_process_usage() -> Option<ProcessUsage> {
    None
}

/// Sample process peak resident set size in KiB.
#[cfg(unix)]
pub fn peak_rss_kib() -> Option<u64> {
    sampled_peak_rss(
        |usage| {
            // SAFETY: usage points to an initialized writable rusage value.
            unsafe { libc::getrusage(libc::RUSAGE_SELF, usage) }
        },
        cfg!(target_os = "macos"),
    )
}

/// Sample process peak resident set size in KiB.
#[cfg(not(unix))]
pub fn peak_rss_kib() -> Option<u64> {
    None
}

#[cfg(unix)]
fn sampled_peak_rss(
    sample: impl FnOnce(&mut libc::rusage) -> libc::c_int,
    bytes: bool,
) -> Option<u64> {
    // SAFETY: rusage contains only integer fields and integer-only time values.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    if sample(&mut usage) != 0 {
        return None;
    }
    let rss = u64::try_from(usage.ru_maxrss).ok()?;
    // Darwin reports bytes; Linux and the other supported Unix targets use KiB.
    Some(if bytes { rss / 1024 } else { rss })
}

#[cfg(unix)]
fn from_sample(status: libc::c_int, usage: &libc::rusage, bytes: bool) -> Option<ProcessUsage> {
    if status != 0 {
        return None;
    }
    let rss = u64::try_from(usage.ru_maxrss).ok()?;
    Some(ProcessUsage {
        user: timeval(usage.ru_utime)?,
        sys: timeval(usage.ru_stime)?,
        peak_rss_kib: if bytes { rss / 1024 } else { rss },
    })
}

#[cfg(unix)]
fn timeval(time: libc::timeval) -> Option<Duration> {
    Some(
        Duration::from_secs(u64::try_from(time.tv_sec).ok()?)
            + Duration::from_micros(u64::try_from(time.tv_usec).ok()?),
    )
}

#[cfg(test)]
mod tests;

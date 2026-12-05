//! Process-lifetime memory diagnostics, sampled only at the verbose CLI boundary.

#[cfg(unix)]
pub(super) fn peak_rss_kib() -> Option<u64> {
    sampled_peak_rss(
        |usage| {
            // SAFETY: usage points to an initialized writable rusage value.
            unsafe { libc::getrusage(libc::RUSAGE_SELF, usage) }
        },
        cfg!(target_os = "macos"),
    )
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

#[cfg(not(unix))]
pub(super) fn peak_rss_kib() -> Option<u64> {
    None
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

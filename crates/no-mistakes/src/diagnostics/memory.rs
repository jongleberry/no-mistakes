//! Process-lifetime memory diagnostics, sampled only at the verbose CLI boundary.

pub(super) fn peak_rss_kib() -> Option<u64> {
    no_mistakes_invocation::platform::process_usage::peak_rss_kib()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

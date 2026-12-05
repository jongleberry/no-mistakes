//! Process-lifetime memory line formatter; OS sampling comes from platform hooks.

pub fn memory_line(verbose: bool, rss: Option<u64>) -> Option<String> {
    diagnostic(verbose, || rss)
}

fn diagnostic(verbose: bool, sample: impl FnOnce() -> Option<u64>) -> Option<String> {
    verbose.then(sample).flatten().map(format_peak_rss)
}

fn format_peak_rss(rss: u64) -> String {
    format!("[memory] peak_rss_kib: {rss}\n")
}

pub(super) fn peak_rss_kib() -> Option<u64> {
    super::platform_hooks::peak_rss_kib()
}

#[cfg(test)]
mod tests;

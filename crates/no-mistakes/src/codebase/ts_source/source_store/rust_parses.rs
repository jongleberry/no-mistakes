use super::SourceStore;
use std::sync::atomic::Ordering;

impl SourceStore {
    pub(crate) fn record_rust_parse(&self) {
        self.rust_parse_count.fetch_add(1, Ordering::Relaxed);
        self.increment("rust.syn_parses", 1);
    }

    #[doc(hidden)]
    pub fn rust_parse_count(&self) -> usize {
        self.rust_parse_count.load(Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn has_prepared_rust_scans(&self) -> bool {
        self.rust_scans.get().is_some_and(|plan| !plan.is_empty())
    }
}

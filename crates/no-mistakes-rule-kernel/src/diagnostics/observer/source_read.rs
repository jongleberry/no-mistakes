#![expect(
    clippy::disallowed_methods,
    reason = "InvocationObserver owns the enabled instrumentation clock."
)]
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

impl super::InvocationObserver {
    /// Time a physical source read without taking a lock across Rayon workers.
    /// Reads no clock unless verbose diagnostics are enabled.
    pub fn trace_source_read<T>(&self, operation: impl FnOnce() -> T) -> T {
        let Some(total_nanos) = &self.source_read_nanos else {
            return operation();
        };
        let started = Instant::now();
        let result = operation();
        let nanos = started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        total_nanos.fetch_add(nanos, Ordering::Relaxed);
        result
    }

    pub(super) fn source_read_duration(&self) -> Option<Duration> {
        let nanos = self.source_read_nanos.as_ref()?.load(Ordering::Relaxed);
        (nanos > 0).then(|| Duration::from_nanos(nanos))
    }
}

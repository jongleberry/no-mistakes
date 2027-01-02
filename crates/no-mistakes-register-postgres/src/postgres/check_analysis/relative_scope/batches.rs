//! Keep batch scratch bounded by the active pool and return results in file order.
use no_mistakes_core::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use rayon::prelude::*;

pub(super) fn map<T: Send, R: Send>(
    items: &mut [T],
    work: impl Fn(&mut [T]) -> R + Sync,
) -> Vec<R> {
    if items.is_empty() {
        return Vec::new();
    }
    let workers = rayon::current_num_threads();
    if workers == 1 || items.len() == 1 {
        return vec![work(items)];
    }
    let observer = current();
    let size = items.len().div_ceil(workers * 4);
    items
        .par_chunks_mut(size)
        .map(|batch| {
            with_observer(observer.clone(), || {
                with_timing_kind(TimingKind::Parallel, || work(batch))
            })
        })
        .collect()
}

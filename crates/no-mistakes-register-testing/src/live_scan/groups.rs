//! Each group owns its projection and reachability. Use spare Rayon workers,
//! bounding the number of simultaneous ownership indexes even in large pools.
use anyhow::Result;
use no_mistakes_core::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use rayon::iter::{IndexedParallelIterator, IntoParallelIterator, ParallelIterator};
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_GROUPS: usize = 4;

pub(super) fn scan<G: Sync, T: Send>(
    groups: &[G],
    evaluate: impl Fn(&G) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    let workers = groups
        .len()
        .min(rayon::current_num_threads())
        .min(MAX_GROUPS);
    if workers < 2 {
        return groups.iter().map(evaluate).collect();
    }
    let next = AtomicUsize::new(0);
    let observer = current();
    let worker = || {
        with_observer(observer.clone(), || {
            with_timing_kind(TimingKind::Parallel, || {
                let mut output = Vec::new();
                loop {
                    // Group sizes vary widely. Claim more work as soon as a scan finishes.
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(group) = groups.get(index) else {
                        break;
                    };
                    let result = evaluate(group);
                    let failed = result.is_err();
                    output.push((index, result));
                    if failed {
                        // Finish earlier claims before selecting the first error.
                        // No worker should start another expensive scan.
                        next.store(groups.len(), Ordering::Relaxed);
                        break;
                    }
                }
                output
            })
        })
    };
    let mut results: Vec<_> = (0..workers)
        .into_par_iter()
        .with_max_len(1)
        .flat_map_iter(|_| worker())
        .collect();
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests;

//! A group owns its mock projection and reachability. Keep at most two ownership
//! indexes live, even in a large pool, and publish results in setup order.
use anyhow::Result;
use no_mistakes_core::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) fn scan<G: Sync, T: Send>(
    groups: &[G],
    evaluate: impl Fn(&G) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    if groups.len() < 2 || rayon::current_num_threads() == 1 {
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
                        // Finish any earlier group already claimed by the other
                        // worker, but do not start another expensive scan.
                        next.store(groups.len(), Ordering::Relaxed);
                        break;
                    }
                }
                output
            })
        })
    };
    let (mut first, second) = rayon::join(worker, worker);
    first.extend(second);
    first.sort_unstable_by_key(|(index, _)| *index);
    first.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests;

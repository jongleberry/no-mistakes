use super::undecided::Gaps;
use no_mistakes_core::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use no_mistakes_core::fx::PathSet;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Output {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) uncertain: Vec<RuleFinding>,
    pub(super) undecided_use: bool,
    pub(super) reached_files: PathSet,
}

type Root<'a> = (PathBuf, &'a str);

pub(super) fn collect(
    roots: &[Root<'_>],
    gaps: &Gaps<'_>,
    walk: impl Fn(&[Root<'_>]) -> Output + Sync,
) -> Output {
    // An undecided target can be shared by many origins. Keep one walk cache
    // for the whole application when those links exist.
    if roots.len() < 2 || !gaps.is_empty() || rayon::current_num_threads() == 1 {
        return walk(roots);
    }
    let observer = current();
    if let Some(observer) = observer.as_ref().filter(|o| o.detailed()) {
        observer.increment("forbidden_dependencies.parallel_roots", roots.len() as u64);
    }
    // Give idle workers more batches to steal when adjacent roots have very
    // different fan-out. Keep at most four partial file sets per worker.
    let width = roots.len().div_ceil(4 * rayon::current_num_threads());
    let batches: Vec<_> = roots
        .par_chunks(width)
        .map(|batch| {
            with_observer(observer.clone(), || {
                with_timing_kind(TimingKind::Parallel, || walk(batch))
            })
        })
        .collect();

    // Indexed collection preserves selector order, including advisory order.
    let mut output = Output::default();
    for batch in batches {
        output.findings.extend(batch.findings);
        output.uncertain.extend(batch.uncertain);
        output.undecided_use |= batch.undecided_use;
        output.reached_files.extend(batch.reached_files);
    }
    output
}

#[cfg(test)]
mod tests;

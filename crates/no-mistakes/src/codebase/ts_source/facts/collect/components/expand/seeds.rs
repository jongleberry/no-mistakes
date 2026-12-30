use super::TsFileFacts;
use crate::codebase::dependencies::graph::TsFactLookup;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

type Gaps = Vec<(PathBuf, String)>;

pub(super) fn scan(
    seeds: &[&PathBuf],
    lookup: &dyn TsFactLookup,
    enqueue: impl Fn(&Path, &TsFileFacts, &mut Vec<PathBuf>, &mut Gaps) + Sync,
    frontier: &mut Vec<PathBuf>,
    gaps: &mut Gaps,
) {
    let observer = crate::diagnostics::current();
    // Indexed collection keeps results in seed order regardless of completion order.
    let results: Vec<_> = seeds
        .par_iter()
        .map(|path| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let mut next = Vec::new();
                let mut missing = Vec::new();
                if let Some(file) = lookup.get_ts_facts(path) {
                    enqueue(path, file, &mut next, &mut missing);
                }
                (next, missing)
            })
        })
        .collect();
    for (next, missing) in results {
        frontier.extend(next);
        gaps.extend(missing);
    }
}

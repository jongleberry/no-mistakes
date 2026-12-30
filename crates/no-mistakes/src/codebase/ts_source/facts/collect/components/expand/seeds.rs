use super::TsFileFacts;
use crate::codebase::dependencies::graph::TsFactLookup;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

type Gaps = Vec<(PathBuf, String)>;

pub(super) fn scan(
    paths: &[PathBuf],
    has_components: bool,
    seen: &mut std::collections::HashSet<PathBuf>,
    lookup: &dyn TsFactLookup,
    enqueue: impl Fn(&Path, &TsFileFacts, &mut Vec<PathBuf>, &mut Gaps) + Sync,
    frontier: &mut Vec<PathBuf>,
    gaps: &mut Gaps,
) {
    // Component seeds must reach the frontier without being marked visited.
    let seeds: Vec<_> = paths
        .iter()
        .filter_map(|path| {
            let component = has_components && super::is_component(path);
            (component || seen.insert(path.clone())).then_some((path, component))
        })
        .collect();
    let observer = crate::diagnostics::current();
    // Indexed collection keeps results in seed order regardless of completion order.
    let results: Vec<_> = crate::perf_trace::trace("components.seed_imports", || {
        seeds
            .par_iter()
            .map(|&(path, component)| {
                if component {
                    return (vec![path.clone()], Vec::new());
                }
                crate::diagnostics::with_observer(observer.clone(), || {
                    let mut next = Vec::new();
                    let mut missing = Vec::new();
                    if let Some(file) = lookup.get_ts_facts(path) {
                        enqueue(path, file, &mut next, &mut missing);
                    }
                    (next, missing)
                })
            })
            .collect()
    });
    for (next, missing) in results {
        frontier.extend(next);
        gaps.extend(missing);
    }
}

//! Bound temporary maps by worker count and keep parse failures in inventory order.
use super::{
    embedded, CheckFactMap, CheckFactPlan, Path, PathBuf, PreparedPostgresFacts, SourceStore,
};
use crate::postgres::statement_facts::SqlLocationDemand;
use no_mistakes_core::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use rayon::prelude::*;

pub(super) fn collect(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    plan: &CheckFactPlan,
    facts: &CheckFactMap,
    demand: SqlLocationDemand,
    out: &mut PreparedPostgresFacts,
) {
    let workers = rayon::current_num_threads();
    if workers == 1 || files.len() < 2 {
        return embedded::collect(root, files, sources, plan, facts, demand, out);
    }
    let observer = current();
    // Give work stealing room when only part of the tree contains SQL.
    let size = files.len().div_ceil(workers * 4);
    let batches: Vec<_> = files
        .par_chunks(size)
        .map(|paths| {
            with_observer(observer.clone(), || {
                with_timing_kind(TimingKind::Parallel, || {
                    let mut batch = PreparedPostgresFacts::default();
                    embedded::collect(root, paths, sources, plan, facts, demand, &mut batch);
                    batch
                })
            })
        })
        .collect();
    for batch in batches {
        out.held.extend(batch.held);
        out.native_held.extend(batch.native_held);
        out.embedded.extend(batch.embedded);
        out.fragments.extend(batch.fragments);
        out.embedded_parse_failures
            .extend(batch.embedded_parse_failures);
        out.non_ts_embedded.extend(batch.non_ts_embedded);
        out.ratchet_non_ts.extend(batch.ratchet_non_ts);
        out.ratchet_trees.extend(batch.ratchet_trees);
        out.ratchet_python_literals
            .extend(batch.ratchet_python_literals);
    }
}

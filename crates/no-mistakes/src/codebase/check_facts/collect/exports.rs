use super::{Arc, CheckFactPlan, CheckFileFacts, FileIdMap, HashSet, Path, PathBuf};
use crate::codebase::dependencies::graph::{export_targets, ExportProjection, ExportScope};
use crate::codebase::ts_source::SourceStore;

pub(super) fn collect(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    (files, graph_only): (&[PathBuf], &[PathBuf]),
    (plan, graph_plan): (&CheckFactPlan, &CheckFactPlan),
    ts: &mut FileIdMap<CheckFileFacts>,
    scope: &Arc<ExportScope>,
) -> Arc<ExportProjection> {
    let only: HashSet<_> = graph_only.iter().collect();
    scope.project(files, session.session, |wave, resolver, visible| {
        let (extra, primary): (Vec<_>, Vec<_>) = wave
            .iter()
            .filter(|p| !ts.contains_key(p))
            .cloned()
            .partition(|p| only.contains(p));
        for (paths, demand) in [(primary, plan), (extra, graph_plan)] {
            for (path, entry) in super::super::collect_helpers::collect_fact_entries_with_sources(
                session, root, &paths, demand, None, sources,
            ) {
                ts.insert(path, entry);
            }
        }
        wave.iter()
            .filter_map(|p| Some((p, ts.get(p)?)))
            .flat_map(|(p, f)| export_targets(&f.ts, p, resolver, visible))
            .collect()
    })
}

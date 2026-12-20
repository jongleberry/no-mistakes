use super::{DepGraph, EdgeKind, FxHashSet, HashSet, PathBuf, RULE_ID, Result, site_source_node};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::CheckInputFailure;
use std::collections::BTreeSet;

// A broken helper can remove the very edge that would have led to the interrupt.
// Consult the call prerequisites only for default exports below a selected boundary.
pub(super) fn register(
    graph: &DepGraph,
    selected: &[PathBuf],
    session: Option<&AnalysisSession>,
) -> Result<()> {
    if graph.parse_errors().next().is_none() {
        return Ok(());
    }
    let roots: Vec<_> = selected
        .iter()
        .flat_map(|file| {
            graph
                .resolve_exported_callable_root(file, "default")
                .unwrap_or_default()
        })
        .collect();
    let kinds = HashSet::from([EdgeKind::Call, EdgeKind::ReactRender]);
    let reached: FxHashSet<_> = graph
        .deps_of(&roots, None, Some(&kinds))
        .into_iter()
        .map(|entry| entry.node)
        .chain(roots)
        .collect();
    let failed: BTreeSet<_> = graph
        .failed_call_sites()
        .filter(|site| reached.contains(&site_source_node(site)))
        .flat_map(|site| graph.failed_call_sources(site))
        .chain(selected)
        .collect();
    for file in failed {
        if let Some(error) = graph.parse_error(file) {
            let result: Result<()> = Err(CheckInputFailure::source(file.clone(), error).into());
            if let Some(session) = session {
                session.capture_check_result(RULE_ID, result)?;
            } else {
                result?;
            }
        }
    }
    Ok(())
}

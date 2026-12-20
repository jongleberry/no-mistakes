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
            record(session, CheckInputFailure::source(file.clone(), error))?;
        }
    }
    Ok(())
}

pub(super) fn check_factory(
    shared: &crate::codebase::check_facts::CheckFactMap,
    file: &std::path::Path,
    session: Option<&AnalysisSession>,
) -> Result<()> {
    if let Some(factory) = shared.ts.get(file).and_then(|facts| {
        use crate::codebase::dependencies::extract::ValueExpression;
        let ts = &facts.ts;
        // Direct default expressions have a synthetic binding named "default".
        let local = ts
            .exported_bindings
            .iter()
            .find(|export| export.exported == "default" && export.specifier.is_none())
            .map_or("default", |export| export.local.as_str());
        let binding = ts
            .value_flow
            .bindings
            .iter()
            .find(|binding| binding.scope == 0 && binding.name == local)?;
        let ValueExpression::Call(start, end) = binding.value else {
            return None;
        };
        ts.value_flow
            .calls
            .iter()
            .find(|call| call.offset == start && call.end == end)
            .map(|call| &call.source_callee)
    }) {
        let failure = CheckInputFailure::source(
            file,
            format!(
                "Cannot analyze the default component returned by {factory}(). Export a function component directly so navigation interrupts can be traced."
            ),
        );
        record(session, failure)?;
    }
    Ok(())
}

fn record(session: Option<&AnalysisSession>, failure: CheckInputFailure) -> Result<()> {
    let result: Result<()> = Err(failure.into());
    if let Some(session) = session {
        session.capture_check_result(RULE_ID, result)?;
        Ok(())
    } else {
        result
    }
}

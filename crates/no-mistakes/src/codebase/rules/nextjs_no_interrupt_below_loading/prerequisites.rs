use super::{DepGraph, EdgeKind, FxHashSet, HashSet, PathBuf, RULE_ID, Result, site_source_node};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_outcome::CheckInputFailure;
use no_mistakes_rule_kernel::suppression::{
    SuppressedFinding, SuppressionTarget, suppress_domain_findings_with_sources,
};
use std::collections::BTreeSet;
use std::path::Path;

// A broken helper can remove the very edge that would have led to the interrupt.
// Consult the call, JSX render, and default re-export prerequisites only for
// default exports below a selected boundary.
pub(super) fn register(
    graph: &DepGraph,
    shared: &CheckFactMap,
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
    let mut failed: BTreeSet<&Path> = graph
        .failed_call_sites()
        .filter(|site| reached.contains(&site_source_node(site)))
        .flat_map(|site| graph.failed_call_sources(site))
        .chain(selected)
        .map(PathBuf::as_path)
        .collect();
    collect_failed_jsx_renders(graph, shared, selected, &reached, &mut failed);
    collect_failed_default_reexports(graph, shared, selected, &mut failed);
    for file in failed {
        if let Some(error) = graph.parse_error(file) {
            record(session, CheckInputFailure::source(file.to_path_buf(), error))?;
        }
    }
    Ok(())
}

fn collect_failed_jsx_renders<'a>(
    graph: &'a DepGraph,
    shared: &'a CheckFactMap,
    selected: &'a [PathBuf],
    reached: &'a FxHashSet<crate::codebase::dependencies::graph::NodeId>,
    failed: &mut BTreeSet<&'a Path>,
) {
    let owners = selected
        .iter()
        .map(PathBuf::as_path)
        .chain(reached.iter().filter_map(|node| node.as_file()));
    for owner in owners {
        let Some(facts) = shared.ts.get(owner) else {
            continue;
        };
        let ts = &facts.ts;
        for &(reference, _) in &ts.value_flow.callbacks.jsx_renders {
            let Some(sym) = ts.symbol_references.get(reference) else {
                continue;
            };
            let root_name = sym.callee.split('.').next().unwrap_or(&sym.callee);
            for binding in ts
                .imported_bindings
                .iter()
                .filter(|b| !b.is_type_only && b.local == root_name)
            {
                if let Some(target) = graph.resolved_import_file(owner, &binding.specifier) {
                    if graph.parse_error(target).is_some() {
                        failed.insert(target);
                    }
                }
            }
        }
    }
}

fn collect_failed_default_reexports<'a>(
    graph: &'a DepGraph,
    shared: &'a CheckFactMap,
    selected: &'a [PathBuf],
    failed: &mut BTreeSet<&'a Path>,
) {
    let mut queue: Vec<(&'a Path, &'a str)> =
        selected.iter().map(|file| (file.as_path(), "default")).collect();
    let mut seen: FxHashSet<(&'a Path, &'a str)> = FxHashSet::default();
    while let Some((file, name)) = queue.pop() {
        if !seen.insert((file, name)) {
            continue;
        }
        if graph.parse_error(file).is_some() {
            failed.insert(file);
            continue;
        }
        let Some(facts) = shared.ts.get(file) else {
            continue;
        };
        let ts = &facts.ts;
        for export in ts.exported_bindings.iter().filter(|e| e.exported == name) {
            if let Some(specifier) = export.specifier.as_deref() {
                if let Some(target) = graph.resolved_import_file(file, specifier) {
                    queue.push((target, export.local.as_str()));
                }
            } else {
                for binding in ts
                    .imported_bindings
                    .iter()
                    .filter(|b| !b.is_type_only && b.local == export.local)
                {
                    if let Some(target) = graph.resolved_import_file(file, &binding.specifier) {
                        queue.push((target, binding.imported.as_str()));
                    }
                }
            }
        }
    }
}

pub(super) fn check_factory(
    root: &std::path::Path,
    graph: &DepGraph,
    shared: &crate::codebase::check_facts::CheckFactMap,
    file: &std::path::Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    session: Option<&AnalysisSession>,
    suppressed: &mut Vec<SuppressedFinding>,
) -> Result<()> {
    let Some((target, local)) = graph.resolve_exported_value_binding(file, "default") else {
        return Ok(());
    };
    let Some(factory) = shared
        .ts
        .get(target)
        .and_then(|facts| factory_callee(&facts.ts, local))
    else {
        return Ok(());
    };
    let message = format!(
        "Cannot analyze the default component returned by {factory}(). Export a function component directly so navigation interrupts can be traced."
    );
    if let Some(sources) = sources {
        let relative = crate::codebase::ts_source::relative_slash_path(root, file);
        let mut hidden = vec![(relative, message.clone())];
        let accounting =
            suppress_domain_findings_with_sources(root, &mut hidden, sources, |diagnostic| {
                SuppressionTarget {
                    domain: "incomplete",
                    rule: RULE_ID,
                    file: &diagnostic.0,
                    line: None,
                    reason: &diagnostic.1,
                    identity: None,
                }
            });
        if !accounting.is_empty() {
            suppressed.extend(accounting);
            if let Some(session) = session {
                session.record_check_file_analysis_gap(RULE_ID, file);
            }
            return Ok(());
        }
    }
    record(session, CheckInputFailure::source(file, message))
}

fn factory_callee<'a>(
    ts: &'a crate::codebase::ts_source::facts::TsFileFacts,
    mut local: &'a str,
) -> Option<&'a str> {
    use crate::codebase::dependencies::extract::ValueExpression;
    let mut scope = 0usize;
    let mut seen = FxHashSet::default();
    while seen.insert((scope, local)) {
        let binding = ts
            .value_flow
            .bindings
            .iter()
            .find(|binding| binding.scope == scope && binding.name == local)?;
        match &binding.value {
            ValueExpression::Call(start, end) => {
                return ts
                    .value_flow
                    .calls
                    .iter()
                    .find(|call| call.offset == *start && call.end == *end)
                    .map(|call| call.source_callee.as_str());
            }
            ValueExpression::Named {
                name,
                scope: next_scope,
                ..
            } => {
                local = name.as_str();
                scope = next_scope.unwrap_or(0);
            }
            _ => return None,
        }
    }
    None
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

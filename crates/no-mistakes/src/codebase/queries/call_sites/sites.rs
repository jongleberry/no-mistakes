use super::super::diagnostics::QueryDiagnostics;
use super::super::shared::rel_str;
use super::CallSite;
use crate::codebase::dependencies::extract::{InvocationKind, ValueExpression};
use crate::codebase::dependencies::graph::{CallRoot, DepGraph};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub struct PreparedCallSitesProjection<'a> {
    pub graph: &'a DepGraph,
    pub facts: &'a crate::codebase::ts_source::facts::TsFactMap,
    pub files: &'a [PathBuf],
    pub diagnostics: &'a std::sync::Arc<QueryDiagnostics>,
}

pub(super) fn project_sites(
    root: &Path,
    file: &Path,
    export_name: &str,
    projection: &PreparedCallSitesProjection<'_>,
) -> Vec<CallSite> {
    let targets = projection
        .graph
        .expand_call_roots(&[CallRoot::Function {
            file: file.to_path_buf(),
            symbol: export_name.to_string(),
        }])
        .into_iter()
        .collect();
    // A factory can return a different function on each invocation. Compare
    // the exported const itself, without attributing every result to the factory.
    let value = projection
        .graph
        .resolve_exported_value_binding(file, export_name)
        .filter(|(producer, local)| {
            projection.facts.get(*producer).is_some_and(|facts| {
                facts.value_flow.bindings.iter().any(|binding| {
                    binding.scope == 0
                        && binding.name == *local
                        && binding.immutable
                        && matches!(binding.value, ValueExpression::Call(..))
                })
            })
        });
    let mut sites: Vec<_> = projection
        .files
        .par_iter()
        .flat_map(|path| {
            sites_for_file(
                path,
                &targets,
                value,
                root,
                projection.graph,
                projection.facts.get(path),
            )
        })
        .collect();
    sites.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    sites
}

fn sites_for_file(
    path: &Path,
    targets: &crate::fx::FxHashSet<crate::codebase::dependencies::NodeId>,
    value: Option<(&Path, &str)>,
    root: &Path,
    graph: &DepGraph,
    facts: Option<&crate::codebase::ts_source::facts::TsFileFacts>,
) -> Vec<CallSite> {
    let Some(facts) = facts.filter(|facts| facts.parse_error.is_none()) else {
        return Vec::new();
    };
    // A chained method and its receiver call start at the same byte.
    let invocations: crate::fx::FxHashSet<_> = graph
        .call_sites_in_file(path)
        .iter()
        .filter(|site| site.invocation == InvocationKind::Call)
        .filter(|site| site.target_nodes().any(|node| targets.contains(node)))
        .map(|site| (site.offset, site.source_callee.as_str()))
        .collect();
    if invocations.is_empty() && value.is_none() {
        return Vec::new();
    }
    // Value flow and the graph share normalized names (including call/apply).
    // Match the raw argument shapes by the complete expression span.
    let spans: crate::fx::FxHashSet<_> = facts
        .value_flow
        .calls
        .iter()
        .filter(|call| {
            invocations.contains(&(call.offset, call.source_callee.as_str()))
                || (!call.bound
                    && value.is_some_and(|target| {
                        calls_factory_result(graph, path, &call.callee, target)
                    }))
        })
        .map(|call| (call.offset, call.end))
        .collect();
    facts
        .call_sites
        .iter()
        .filter(|raw| spans.contains(&(raw.offset, raw.end)))
        .map(|raw| CallSite {
            file: rel_str(path, root),
            line: raw.line,
            caller: raw.caller.clone(),
            arg_count: raw.arg_count,
            has_spread: raw.has_spread,
            args: raw.args.clone(),
            reference_only: false,
        })
        .collect()
}

fn calls_factory_result(
    graph: &DepGraph,
    path: &Path,
    callee: &ValueExpression,
    (producer, local): (&Path, &str),
) -> bool {
    match callee {
        ValueExpression::Named {
            name,
            scope: Some(0),
            ..
        } => path == producer && name == local,
        // Imports have no local lexical frame. The canonical selector follows
        // aliases and barrels, while a parameter or block shadow has its own scope.
        ValueExpression::Named {
            name, scope: None, ..
        } => graph
            .imported_value(path, name)
            .is_some_and(|(file, binding)| file == producer && binding == local),
        _ => false,
    }
}

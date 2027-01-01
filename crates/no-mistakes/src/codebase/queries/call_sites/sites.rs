use super::super::diagnostics::QueryDiagnostics;
use super::super::shared::rel_str;
use super::CallSite;
use crate::codebase::dependencies::extract::{ImportKind, InvocationKind, ValueExpression};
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
            projection.facts.get(producer).is_some_and(|facts| {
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
        .filter(|site| {
            matches!(
                site.invocation,
                InvocationKind::Call | InvocationKind::Construct
            )
        })
        .filter(|site| site.target_nodes().any(|node| targets.contains(node)))
        .map(|site| (site.offset, site.source_callee.as_ref()))
        .collect();
    if invocations.is_empty() && value.is_none() {
        return Vec::new();
    }
    // Use the import targets already selected for this caller. Enabling extra
    // selector edges here would widen the graph shared with batched checks.
    let mut imports = crate::fx::fx_set();
    let mut namespaces = crate::fx::fx_map();
    if let Some(target) = value {
        for binding in facts
            .imported_bindings
            .iter()
            .filter(|binding| !binding.is_type_only)
        {
            let Some(module) = graph.resolved_runtime_import_file_for_kind(
                path,
                &binding.specifier,
                ImportKind::Static,
            ) else {
                continue;
            };
            if binding.imported == "*" {
                namespaces.insert(binding.local.as_str(), module);
            } else if graph.resolve_exported_value_binding(module, &binding.imported)
                == Some(target)
            {
                imports.insert(binding.local.as_str());
            }
        }
    }
    // Only graph-proven targets may use normalized call/apply names. A
    // factory can return an object with its own method of the same name.
    let spans: crate::fx::FxHashMap<_, _> = facts
        .value_flow
        .calls
        .iter()
        .filter_map(|call| {
            let span = (call.offset, call.end);
            if invocations.contains(&(call.offset, call.source_callee.as_str())) {
                return Some((span, None));
            }
            let target = value?;
            (!call.bound
                && calls_factory_result(&imports, &namespaces, graph, path, &call.callee, target))
            .then_some((span, Some(call.source_callee.as_str())))
        })
        .collect();
    facts
        .call_sites
        .iter()
        .filter(|raw| {
            spans
                .get(&(raw.offset, raw.end))
                .is_some_and(|required| required.is_none_or(|name| name == raw.callee))
        })
        .chain(
            facts
                .constructors
                .iter()
                .filter(|raw| invocations.contains(&(raw.offset, raw.callee.as_str()))),
        )
        .map(|raw| CallSite {
            file: rel_str(path, root),
            line: raw.line,
            caller: raw.caller.clone(),
            arg_count: raw.arg_count,
            has_spread: raw.has_spread,
            args: raw.args.clone(),
            reference_only: false,
            possible: false,
        })
        .collect()
}

fn calls_factory_result(
    imports: &crate::fx::FxHashSet<&str>,
    namespaces: &crate::fx::FxHashMap<&str, &Path>,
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
        // Imports have no local lexical frame. Shadows have their own scope.
        ValueExpression::Named {
            name, scope: None, ..
        } => imports.contains(name.as_str()),
        ValueExpression::Member(receiver, member) => {
            let ValueExpression::Named {
                name, scope: None, ..
            } = receiver.as_ref()
            else {
                return false;
            };
            namespaces
                .get(name.as_str())
                .and_then(|module| graph.resolve_exported_value_binding(module, member))
                == Some((producer, local))
        }
        _ => false,
    }
}

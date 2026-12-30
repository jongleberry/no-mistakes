use super::super::config::{names_global, UnknownCalls};
use super::{roots, ApplicationCheck, NodeId, PathBuf, ResolvedCallSite, Result, RULE_ID};
use anyhow::Context;
use no_mistakes_core::codebase::dependencies::extract::{InvocationKind, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, KnownCallTargetRef};
use no_mistakes_core::codebase::rules::call_policy::root::CallbackSelector;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use std::path::Path;

pub(super) fn expand<'a>(
    input: &ApplicationCheck<'a>,
    target_roots: &[PathBuf],
    scripts: &mut super::components::Scripts<'_>,
) -> Result<(Vec<NodeId>, Vec<&'a ResolvedCallSite>)> {
    let request = roots::ExpandRequest {
        rule: RULE_ID,
        allow_sourceless: false,
        root: input.root,
        roots: &input.options.roots,
        exclude_roots: input.options.exclude_roots.as_ref(),
        graph: input.graph,
        vitest: input.vitest,
        playwright: input.playwright,
        graph_files: input.graph_files,
        target_roots,
    };
    let mut unknown = Vec::new();
    let (nodes, _) = roots::expand_projected(
        request,
        |root, callback| {
            scripts.expand(root, callback, |file, selector| {
                let mut nodes = Vec::new();
                select_file(input, file, selector, &mut nodes, &mut unknown)?;
                Ok(nodes)
            })
        },
        |_, node| node,
    )?;
    // Overlapping selectors can select one occurrence more than once.
    unknown.sort_unstable_by_key(|site| (&site.file, site.offset));
    unknown.dedup_by_key(|site| (&site.file, site.offset));
    Ok((nodes, unknown))
}

fn select_file<'a>(
    input: &ApplicationCheck<'a>,
    file: &Path,
    selector: &CallbackSelector,
    nodes: &mut Vec<NodeId>,
    unknown: &mut Vec<&'a ResolvedCallSite>,
) -> Result<()> {
    let position = selector.argument;
    let sites = input.graph.call_sites_in_file(file);
    if sites.is_empty() {
        return Ok(());
    }
    let facts = input
        .facts
        .and_then(|f| f.get_ts_facts(file))
        .with_context(|| format!("{RULE_ID}: missing callback facts for {}", file.display()))?;
    let calls: FxHashMap<_, _> = facts
        .value_flow
        .calls
        .iter()
        .map(|call| (call.offset, call))
        .collect();
    let scopes: FxHashMap<_, _> = facts
        .callable_scope_ids
        .iter()
        .map(|(id, name)| (*id, name))
        .collect();
    let bindings: FxHashMap<_, _> = facts
        .callable_bindings
        .iter()
        .map(|(scope, name, id)| ((*scope, name), *id))
        .collect();
    // A callable declaration survives reassignment in the scope table.
    // Only trust it until the first write to the binding itself.
    let mut writes = FxHashMap::default();
    for write in &facts.value_flow.identifier_writes {
        if write.members.is_empty() {
            let first = writes.entry((write.scope, &write.name)).or_insert(write.at);
            *first = (*first).min(write.at);
        }
    }
    for site in sites {
        if site.invocation != InvocationKind::Call
            || !site.targets().any(|candidate| {
                matches!(candidate.target, KnownCallTargetRef::Global { name }
                        if names_global(name, &selector.global))
            })
        {
            continue;
        }
        let arg = calls.get(&site.offset).and_then(|call| {
            if call.spread_at.is_some_and(|start| position >= start) {
                None
            } else {
                call.arguments.get(position)
            }
        });
        let id = match arg {
            Some(ValueExpression::Callable(id)) => Some(*id),
            Some(ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            }) => {
                let key = (scope.unwrap_or(0), name);
                bindings
                    .get(&key)
                    .copied()
                    .filter(|_| writes.get(&key).is_none_or(|at| at > offset))
            }
            _ => None,
        };
        if let Some((id, name)) = id.and_then(|id| scopes.get(&id).map(|name| (id, *name))) {
            nodes.push(NodeId::callable(file, name.clone(), id));
        } else if let Some(node) = imported(input.graph, file, facts, arg)? {
            nodes.push(node);
        } else if input.options.unknown_calls == UnknownCalls::Finding {
            unknown.push(site);
        }
    }
    Ok(())
}

fn imported(
    graph: &DepGraph,
    file: &Path,
    facts: &TsFileFacts,
    arg: Option<&ValueExpression>,
) -> Result<Option<NodeId>> {
    let Some(ValueExpression::Named {
        name,
        scope: None | Some(0),
        ..
    }) = arg
    else {
        return Ok(None);
    };
    let Some(binding) = facts
        .imported_bindings
        .iter()
        .find(|b| !b.is_type_only && b.local == *name)
    else {
        return Ok(None);
    };
    let Some(module) = graph.call_module_in(file, &binding.specifier) else {
        return Ok(None);
    };
    for path in std::iter::once(module).chain(
        graph
            .failed_export_sources(module, &binding.imported)
            .map(PathBuf::as_path),
    ) {
        if let Some(error) = graph.parse_error(path) {
            anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
                path.display(),
                error
            ));
        }
    }
    Ok(graph
        .resolve_exported_callable_root(module, &binding.imported)
        .and_then(|mut nodes| nodes.pop()))
}

use super::project_bound::effective_arguments;
use super::project_types::keeps_value;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression, ValueFlowFacts,
};
use crate::codebase::dependencies::graph::{
    DepGraph, KnownCallTargetRef, NodeId, ResolvedCallCandidateRef, ResolvedCallSite, TsFactLookup,
};
use crate::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, FileId,
};
use std::path::{Path, PathBuf};

pub(super) fn project_call_sites(
    file: &Path,
    sites: &[ResolvedCallSite],
    flow: &ValueFlowFacts,
    graph: &DepGraph,
    path_to_id: &FxHashMap<PathBuf, FileId>,
    facts: &CheckFactMap,
) -> Vec<CallSite> {
    let mut calls_by_key: FxHashMap<(u32, &str), Vec<&ValueCall>> = FxHashMap::default();
    let mut calls_by_span: FxHashMap<(u32, u32), &ValueCall> = FxHashMap::default();
    for call in &flow.calls {
        calls_by_key
            .entry((call.offset, call.source_callee.as_str()))
            .or_default()
            .push(call);
        calls_by_span.insert((call.offset, call.end), call);
    }
    let bindings: FxHashMap<(usize, &str), &ValueExpression> = flow
        .bindings
        .iter()
        .filter(|b| keeps_value(b))
        .map(|b| ((b.scope, b.name.as_str()), &b.value))
        .collect();
    let mut cursors: FxHashMap<(u32, &str), usize> = FxHashMap::default();
    let mut call_sites = Vec::new();
    for site in sites
        .iter()
        .filter(|site| site.invocation == InvocationKind::Call)
    {
        let key = (site.offset, site.source_callee.as_str());
        let cursor = cursors.entry(key).or_insert(0);
        let call = calls_by_key
            .get(&key)
            .and_then(|list| list.get(*cursor).copied());
        *cursor += 1;
        if flow.deferred_calls.contains(&site.offset) {
            continue;
        }
        let Some(call) =
            call.filter(|c| !c.bound && !flow.tagged_templates.contains_key(&(c.offset, c.end)))
        else {
            continue;
        };
        let (arguments, spread_at) =
            effective_arguments(file, call, &calls_by_span, &bindings, graph, facts);
        let mut callee_expr = project_arg_expr(&call.callee);
        // A spread loses element precision, but the receiver is still an eager array.
        if flow
            .held_client
            .array_receivers
            .contains(&(call.offset, call.end))
        {
            if let ArgExpr::Member(receiver, _) = &mut callee_expr {
                **receiver = ArgExpr::Array;
            }
        }
        let span = (call.offset, call.end);
        let mut projected = CallSite {
            caller_id: site.caller_id.map(|id| id.0),
            line: site.line,
            offset: site.offset,
            end: call.end,
            awaited: flow.held_client.awaited_calls.contains(&span),
            callback_join: flow.held_client.callback_joins.contains(&span),
            source_callee: site.source_callee.clone(),
            callee_expr,
            // Bound arguments capture values at bind time, before the current aliases.
            bound_count: if spread_at.is_some_and(|index| index >= arguments.len()) {
                arguments.len()
            } else {
                arguments.len().saturating_sub(call.arguments.len())
            },
            arguments,
            spread_at,
            target: CallTarget::Unknown,
        };
        if site.alternatives.is_empty() {
            // Match arguments once per physical call, then follow each candidate.
            let multiple = site.targets().len() > 1;
            for candidate in site.targets() {
                projected.target = project_call_target(candidate, path_to_id, facts);
                // Pool identity is indexed by offset. Keep the physical call last
                // without choosing an arbitrary factory among multiple targets.
                if multiple {
                    call_sites.push(projected.clone());
                    projected.target = CallTarget::Unknown;
                }
            }
        }
        call_sites.push(projected);
    }
    call_sites
}

pub(super) fn project_arg_expr(expr: &ValueExpression) -> ArgExpr {
    match expr {
        ValueExpression::Named { name, scope, .. } => ArgExpr::Local {
            scope: scope.unwrap_or(0),
            name: name.clone(),
        },
        ValueExpression::Callable(id) => ArgExpr::Callable(id.0),
        ValueExpression::Array(_) => ArgExpr::Array,
        ValueExpression::Object(fields, _) => ArgExpr::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), project_arg_expr(value)))
                .collect(),
        ),
        ValueExpression::Call(start, _) => ArgExpr::Call(*start),
        ValueExpression::Awaited(inner) => project_arg_expr(inner),
        ValueExpression::Member(inner, prop) => {
            ArgExpr::Member(Box::new(project_arg_expr(inner)), prop.clone())
        }
        _ => ArgExpr::Unknown,
    }
}

fn project_call_target(
    candidate: ResolvedCallCandidateRef<'_>,
    path_to_id: &FxHashMap<PathBuf, FileId>,
    facts: &CheckFactMap,
) -> CallTarget {
    let node_callable_id = match candidate.node {
        Some(NodeId::Symbol { callable_id, .. }) => *callable_id,
        _ => None,
    };
    match candidate.target {
        KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            repository_target,
            callable_id,
        } => {
            if let Some((target_path, scope)) = repository_target {
                if let Some(&file_id) = path_to_id.get(target_path) {
                    let resolved_id = callable_id
                        .or(node_callable_id)
                        .or_else(|| lookup_callable_id(facts, target_path, scope));
                    if let Some(id) = resolved_id {
                        return CallTarget::RepoCallable {
                            callee: CallableKey {
                                file: file_id,
                                callable_id: id.0,
                            },
                            specifier: Some(specifier.to_owned()),
                            export_path: Some(export_path.to_owned()),
                            target_export: Some(scope.to_owned()),
                        };
                    }
                }
            }
            CallTarget::PackageExport {
                specifier: specifier.to_owned(),
                export_path: export_path.to_owned(),
            }
        }
        KnownCallTargetRef::RepositoryFunction { file, scope } => {
            let Some(&file_id) = path_to_id.get(file) else {
                return CallTarget::Unknown;
            };
            let Some(id) = node_callable_id.or_else(|| lookup_callable_id(facts, file, scope))
            else {
                return CallTarget::Unknown;
            };
            CallTarget::RepoCallable {
                callee: CallableKey {
                    file: file_id,
                    callable_id: id.0,
                },
                specifier: None,
                export_path: None,
                target_export: Some(scope.to_owned()),
            }
        }
        _ => CallTarget::Unknown,
    }
}

fn lookup_callable_id(facts: &CheckFactMap, file: &Path, scope: &str) -> Option<CallableId> {
    let tf = facts.get_ts_facts(file)?;
    tf.callable_bindings
        .iter()
        .find(|(s, name, _)| *s == 0 && name == scope)
        .map(|(_, _, id)| *id)
}

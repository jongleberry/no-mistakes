use super::project_bound::effective_arguments;
use super::project_targets::project_call_target;
use super::project_types::keeps_value;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::{
    InvocationKind, ValueCall, ValueExpression, ValueFlowFacts,
};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite};
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{ArgExpr, CallSite, CallTarget, FileId};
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
        let key = (site.offset, site.source_callee.as_ref());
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
            source_callee: site.source_callee.to_string(),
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
        if site.alternatives().is_empty() {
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
        // Explicit fields after a spread still identify a passed handle.
        // Fields that a later spread can overwrite project as unknown.
        ValueExpression::Object(fields, _) | ValueExpression::OpenObject(fields, ..) => {
            ArgExpr::Object(
                fields
                    .iter()
                    .map(|(key, value)| (key.clone(), project_arg_expr(value)))
                    .collect(),
            )
        }
        ValueExpression::Call(start, _) => ArgExpr::Call(*start),
        ValueExpression::Awaited(inner) => project_arg_expr(inner),
        ValueExpression::Member(inner, prop) => {
            ArgExpr::Member(Box::new(project_arg_expr(inner)), prop.clone())
        }
        _ => ArgExpr::Unknown,
    }
}

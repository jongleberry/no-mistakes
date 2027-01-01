use super::project_calls::project_arg_expr;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::{ValueCall, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ImportTarget, TsFactLookup};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_rules::held_client::model::ArgExpr;
use std::path::Path;

pub(super) fn effective_arguments(
    file: &Path,
    call: &ValueCall,
    calls_by_span: &FxHashMap<(u32, u32), &ValueCall>,
    bindings: &FxHashMap<(usize, &str), &ValueExpression>,
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> (Vec<ArgExpr>, Option<usize>) {
    let mut bound_layers: Vec<&ValueCall> = Vec::new();
    let mut visited = FxHashSet::default();
    let mut cursor = &call.callee;
    let mut unknown_prefix = false;
    loop {
        match cursor {
            ValueExpression::Named { scope, name, .. } => {
                let s = scope.unwrap_or(0);
                if !visited.insert((s, name.as_str())) {
                    break;
                }
                if let Some(&init) = bindings.get(&(s, name.as_str())) {
                    cursor = init;
                    continue;
                }
                if s == 0 && imported_callee_is_call_result(file, name, graph, facts) {
                    unknown_prefix = true;
                }
                break;
            }
            ValueExpression::Call(start, end) => {
                let Some(&inner) = calls_by_span.get(&(*start, *end)) else {
                    unknown_prefix = true;
                    break;
                };
                if !inner.bound {
                    unknown_prefix = true;
                    break;
                }
                bound_layers.push(inner);
                cursor = &inner.callee;
            }
            _ => break,
        }
    }
    if unknown_prefix {
        return (Vec::new(), Some(0));
    }
    if bound_layers.is_empty() {
        return (
            call.arguments.iter().map(project_argument).collect(),
            call.spread_at,
        );
    }
    let mut args = Vec::new();
    let mut spread_at = None;
    for layer in bound_layers.into_iter().rev() {
        if let Some(s) = layer.spread_at {
            spread_at = Some(args.len() + s);
            break;
        }
        args.extend(layer.arguments.iter().map(project_argument));
    }
    if spread_at.is_none() {
        spread_at = call.spread_at.map(|s| args.len() + s);
        args.extend(call.arguments.iter().map(project_argument));
    }
    (args, spread_at)
}

// Argument slots and parameter defaults must distinguish `undefined` from an unreadable value.
pub(super) fn project_argument(value: &ValueExpression) -> ArgExpr {
    match value {
        ValueExpression::Undefined => ArgExpr::Undefined,
        _ => project_arg_expr(value),
    }
}

fn imported_callee_is_call_result(
    file: &Path,
    local: &str,
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> bool {
    let Some(tf) = facts.get_ts_facts(file) else {
        return false;
    };
    let Some(import) = tf
        .imported_bindings
        .iter()
        .find(|b| !b.is_type_only && b.local == local)
    else {
        return false;
    };
    let Some(ImportTarget::File(target)) = graph
        .import_targets
        .get(file)
        .and_then(|m| m.get(&import.specifier))
    else {
        return false;
    };
    let Some(target_facts) = facts.get_ts_facts(target) else {
        return false;
    };
    let local_name = target_facts
        .exported_bindings
        .iter()
        .find(|e| e.exported == import.imported)
        .map_or(import.imported.as_str(), |e| e.local.as_str());
    target_facts.value_flow.bindings.iter().any(|b| {
        b.scope == 0 && b.name == local_name && matches!(b.value, ValueExpression::Call(_, _))
    })
}

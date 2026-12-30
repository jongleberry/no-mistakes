use super::is_reassigned_local;
use super::resolve_member::has_receiver_mutation;
use no_mistakes_core::codebase::dependencies::extract::{ValueCall, ValueExpression};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;

#[path = "spreads_expr.rs"]
mod expr;
use expr::expr_references;

pub(super) enum ExpandedArg<'a> {
    Exact(&'a ValueExpression),
    Element(&'a ValueExpression),
    Omitted,
    UnknownSpread,
}

pub(super) fn expanded_argument_at<'a>(
    ts: &'a TsFileFacts,
    call: &'a ValueCall,
    idx: usize,
) -> ExpandedArg<'a> {
    let callbacks = &ts.value_flow.callbacks;
    if call.spread_at.is_none_or(|spread| idx < spread) {
        return ordinary_argument_at(ts, call, idx)
            .map_or(ExpandedArg::Omitted, ExpandedArg::Exact);
    }
    let num_args = call.arguments.len().max(usize::from(
        call.spread_at == Some(0) && call.arguments.is_empty(),
    ));
    let has_spread_facts = (0..num_args).any(|pos| {
        callbacks
            .spread_arguments
            .contains_key(&(call.offset, call.end, pos))
    });
    if !has_spread_facts {
        return ExpandedArg::UnknownSpread;
    }
    let mut expanded_idx = 0usize;
    for pos in 0..num_args {
        let key = (call.offset, call.end, pos);
        match callbacks.spread_arguments.get(&key) {
            None => {
                if expanded_idx == idx {
                    return ordinary_argument_at(ts, call, pos)
                        .map_or(ExpandedArg::Omitted, ExpandedArg::Exact);
                }
                expanded_idx += 1;
            }
            Some(false) => return ExpandedArg::UnknownSpread,
            Some(true) => {
                let Some(elements) = (!callbacks.dynamic_member_arguments.contains(&key))
                    .then(|| {
                        callbacks
                            .invocation_arguments
                            .get(&key)
                            .or_else(|| callbacks.arguments.get(&key))
                    })
                    .flatten()
                    .and_then(|expr| known_spread_elements(ts, expr))
                else {
                    return ExpandedArg::UnknownSpread;
                };
                if idx < expanded_idx + elements.len() {
                    return ExpandedArg::Element(elements[idx - expanded_idx]);
                }
                expanded_idx += elements.len();
            }
        }
    }
    ExpandedArg::Omitted
}

pub(super) fn ordinary_argument_at<'a>(
    ts: &'a TsFileFacts,
    call: &'a ValueCall,
    pos: usize,
) -> Option<&'a ValueExpression> {
    let callbacks = &ts.value_flow.callbacks;
    let key = (call.offset, call.end, pos);
    callbacks
        .invocation_arguments
        .get(&key)
        .or_else(|| callbacks.arguments.get(&key))
        .or_else(|| call.arguments.get(pos))
}

fn known_spread_elements<'a>(
    ts: &'a TsFileFacts,
    expr: &'a ValueExpression,
) -> Option<Vec<&'a ValueExpression>> {
    match expr {
        ValueExpression::Array(fields) => exact_array_elements(fields),
        ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } => tuple_binding_elements(ts, *scope, name),
        _ => None,
    }
}

fn exact_array_elements(
    fields: &FxHashMap<String, ValueExpression>,
) -> Option<Vec<&ValueExpression>> {
    let mut elements = Vec::with_capacity(fields.len());
    for i in 0..fields.len() {
        elements.push(fields.get(&i.to_string())?);
    }
    Some(elements)
}

fn tuple_binding_elements<'a>(
    ts: &'a TsFileFacts,
    scope: usize,
    name: &str,
) -> Option<Vec<&'a ValueExpression>> {
    let mut matches = ts
        .value_flow
        .bindings
        .iter()
        .filter(|b| b.scope == scope && b.name == name);
    let binding = matches.next()?;
    if matches.next().is_some()
        || !binding.immutable
        || binding.invalidated_at.is_some()
        || !binding.mutation_contexts.is_empty()
        || is_reassigned_local(ts, name, scope)
        || has_receiver_mutation(ts, name, Some(scope))
        || ts
            .value_flow
            .identifier_writes
            .iter()
            .any(|w| w.scope == scope && w.name == name)
        || (scope == 0
            && ts
                .exported_bindings
                .iter()
                .any(|e| e.specifier.is_none() && e.local == name))
        || binding_escapes_file(ts, scope, name)
    {
        return None;
    }
    let expr = if let Some(inv) = ts
        .value_flow
        .callbacks
        .invocation_bindings
        .get(&scope)
        .and_then(|map| map.get(name))
    {
        inv
    } else {
        ts.value_flow
            .callbacks
            .bindings
            .get(&scope)
            .and_then(|map| map.get(name))
            .filter(|val| matches!(val, ValueExpression::Array(_)))
            .unwrap_or(&binding.value)
    };
    let ValueExpression::Array(fields) = expr else {
        return None;
    };
    exact_array_elements(fields)
}

fn binding_escapes_file(ts: &TsFileFacts, scope: usize, name: &str) -> bool {
    let vf = &ts.value_flow;
    let refs = |e| expr_references(e, scope, name, true);
    vf.calls.iter().any(|call| {
        expr_references(&call.callee, scope, name, false) || call.arguments.iter().any(refs)
    }) || vf
        .bindings
        .iter()
        .any(|b| !(b.scope == scope && b.name == name) && refs(&b.value))
        || vf.returns.iter().any(|(_, expr)| refs(expr))
        || vf.parameters.iter().any(|p| refs(&p.default))
        || vf
            .callbacks
            .escapes
            .values()
            .flatten()
            .any(|e| refs(&e.value))
        || vf
            .callbacks
            .written_member_values
            .values()
            .flatten()
            .any(|w| refs(&w.value))
}

#[cfg(test)]
#[path = "spreads_tests.rs"]
mod tests;

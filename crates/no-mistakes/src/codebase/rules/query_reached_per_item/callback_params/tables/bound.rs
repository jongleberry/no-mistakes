//! What a name or a call stands for when a table is read.
use super::super::exact_local_callable;
use super::judge::Origin;
use super::TableScope;
use crate::codebase::dependencies::extract::{ValueCall, ValueExpression};

/// The value of an unchanged `const`, with its callbacks when it holds any.
pub(super) fn bound_value<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<&'a ValueExpression> {
    let slot = scope.file_index(origin).binding(binding, name)?;
    if !slot.has_unchanged {
        return None;
    }
    declared_value(scope, origin, name, binding)
}

/// The value that a `const` was declared with, whatever its members are now.
pub(super) fn declared_value<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<&'a ValueExpression> {
    let flow = &origin.ts.value_flow;
    let index = scope.file_index(origin).binding(binding, name)?.immutable?;
    let bound = flow.bindings.get(index)?;
    if let Some(value) = origin
        .ts
        .table_calls
        .known_values
        .get(&binding)
        .and_then(|map| map.get(name))
    {
        return Some(value);
    }
    [
        &flow.callbacks.invocation_bindings,
        &flow.callbacks.bindings,
    ]
    .into_iter()
    .find_map(|bindings| bindings.get(&binding)?.get(name))
    .or(Some(&bound.value))
}

/// The call or `new` at one place of the file.
pub(super) fn call_at<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    start: u32,
    end: u32,
) -> Option<&'a ValueCall> {
    scope.file_index(origin).call(origin.ts, start, end)
}

/// The table whose functions a call returns: the argument of `Object.freeze`,
/// or the receiver of `tasks.slice()`.
pub(super) fn same_members<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    start: u32,
    end: u32,
) -> Option<&'a ValueExpression> {
    let call = call_at(scope, origin, start, end)?;
    let ValueExpression::Member(object, method) = &call.callee else {
        return None;
    };
    let method = method.as_str();
    let returned = match object.as_ref() {
        ValueExpression::Named {
            name, scope: None, ..
        } if name == "Object" => matches!(method, "freeze" | "seal" | "values"),
        // A second argument of `Array.from` makes other elements.
        ValueExpression::Named {
            name, scope: None, ..
        } if name == "Array" => method == "from" && call.arguments.len() == 1,
        _ => {
            let copies = matches!(
                method,
                "slice" | "filter" | "reverse" | "toReversed" | "toSorted"
            );
            return copies.then_some(object.as_ref());
        }
    };
    returned.then(|| argument_of(origin, call, 0)).flatten()
}

pub(super) fn argument_of<'a>(
    origin: Origin<'a>,
    call: &'a ValueCall,
    index: usize,
) -> Option<&'a ValueExpression> {
    let callbacks = &origin.ts.value_flow.callbacks.arguments;
    callbacks
        .get(&(call.offset, call.end, index))
        .or_else(|| call.arguments.get(index))
}

/// The elements of `ids.map((id) => () => load(id))`: what the callback returns.
pub(super) fn mapped<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    start: u32,
    end: u32,
) -> Option<Vec<&'a ValueExpression>> {
    let call = call_at(scope, origin, start, end)?;
    if !matches!(&call.callee, ValueExpression::Member(_, method) if method == "map") {
        return None;
    }
    // A `map` of this repository can return anything.
    let mut sites = scope.graph.call_sites_in_file(origin.file).iter();
    if sites.any(|site| {
        site.offset == start
            && site.source_callee == call.source_callee
            && site.target_nodes().next().is_some()
    }) {
        return None;
    }
    let callback = match argument_of(origin, call, 0)? {
        ValueExpression::Callable(id) => *id,
        ValueExpression::Named {
            name,
            scope: Some(binding),
            ..
        } => exact_local_callable(origin.ts, name, *binding)?,
        _ => return None,
    };
    let flow = &origin.ts.value_flow;
    if flow.async_callables.contains(&callback) || flow.generator_callables.contains(&callback) {
        return None;
    }
    let returns = flow.returns.iter().filter(|(owner, _)| *owner == callback);
    Some(returns.map(|(_, value)| value).collect())
}

/// The functions that `steps.push(run)` adds, or `None` when a write adds what
/// cannot be listed.
pub(super) fn grown_by<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<Vec<&'a ValueExpression>> {
    let index = scope.file_index(origin);
    let Some(entry) = index.mutators(binding, name) else {
        return Some(Vec::new());
    };
    let indices = entry?;
    let mut added = Vec::new();
    for &at in indices {
        if let Some(call) = origin.ts.value_flow.calls.get(at) {
            let all = 0..call.arguments.len();
            added.extend(all.filter_map(|pos| argument_of(origin, call, pos)));
        }
    }
    Some(added)
}

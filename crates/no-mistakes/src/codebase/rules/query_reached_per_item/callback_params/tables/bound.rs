//! What a name or a call stands for when a table is read.
use super::judge::Origin;
use crate::codebase::dependencies::extract::{ValueCall, ValueExpression};

/// The value of an unchanged `const`, with its callbacks when it holds any.
pub(super) fn bound_value<'a>(
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<&'a ValueExpression> {
    let flow = &origin.ts.value_flow;
    let bound = flow
        .bindings
        .iter()
        .find(|bound| bound.scope == binding && bound.name == name)?;
    if !bound.immutable || bound.invalidated_at.is_some() {
        return None;
    }
    resolved_value(origin, name, binding, &bound.value)
}

/// The value that a `const` was declared with, whatever its members are now.
pub(super) fn declared_value<'a>(
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<&'a ValueExpression> {
    let bound = origin
        .ts
        .value_flow
        .bindings
        .iter()
        .find(|bound| bound.scope == binding && bound.name == name && bound.immutable)?;
    resolved_value(origin, name, binding, &bound.value)
}

fn resolved_value<'a>(
    origin: Origin<'a>,
    name: &str,
    binding: usize,
    fallback: &'a ValueExpression,
) -> Option<&'a ValueExpression> {
    let flow = &origin.ts.value_flow;
    let known = (binding, name.to_string());
    if let Some(value) = origin.ts.table_calls.known_values.get(&known) {
        return Some(value);
    }
    [
        &flow.callbacks.invocation_bindings,
        &flow.callbacks.bindings,
    ]
    .into_iter()
    .find_map(|bindings| bindings.get(&binding)?.get(name))
    .or(Some(fallback))
}

/// The call or `new` at one place of the file.
pub(super) fn call_at(origin: Origin<'_>, start: u32, end: u32) -> Option<&ValueCall> {
    let mut calls = origin.ts.value_flow.calls.iter();
    calls
        .find(|call| call.offset == start && call.end == end)
        .map(AsRef::as_ref)
}

/// The argument of `Object.freeze` or `Object.seal`, which return it.
pub(super) fn frozen_object(origin: Origin<'_>, start: u32, end: u32) -> Option<&ValueExpression> {
    let call = call_at(origin, start, end)?;
    let ValueExpression::Member(object, method) = &call.callee else {
        return None;
    };
    let global = matches!(object.as_ref(), ValueExpression::Named { name, scope: None, .. } if name == "Object");
    if !global || !matches!(method.as_str(), "freeze" | "seal") {
        return None;
    }
    let callbacks = &origin.ts.value_flow.callbacks;
    callbacks
        .arguments
        .get(&(start, end, 0))
        .or_else(|| call.arguments.first())
}

/// `steps.push(run)` adds a member that the array literal does not list.
pub(super) fn grows(origin: Origin<'_>, name: &str, binding: usize) -> bool {
    origin.ts.value_flow.calls.iter().any(|call| {
        matches!(&call.callee, ValueExpression::Member(array, method)
            if matches!(method.as_str(), "push" | "unshift" | "splice" | "fill")
                && matches!(array.as_ref(), ValueExpression::Named { name: found, scope: Some(scope), .. }
                    if found == name && *scope == binding))
    })
}

//! Builds and forwards `const` options objects holding tracked executors.

use super::body::{BodyWalker, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::library_built::{built, Built, Property, Value};
use super::model::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind,
};

/// Unwraps `expr ?? {}` and `expr || {}` (recursively) to `expr`.
pub(in crate::embedded::walk) fn unwrap_empty_object_fallback<'a>(
    mut expr: &'a Expression<'a>,
) -> &'a Expression<'a> {
    loop {
        let unwrapped = unwrap_ts_wrappers(expr);
        match unwrapped {
            Expression::LogicalExpression(logical)
                if matches!(
                    logical.operator,
                    LogicalOperator::Coalesce | LogicalOperator::Or
                ) && matches!(
                    unwrap_ts_wrappers(&logical.right),
                    Expression::ObjectExpression(empty) if empty.properties.is_empty()
                ) =>
            {
                expr = &logical.left;
            }
            _ => return unwrapped,
        }
    }
}

fn set_field(
    fields: &mut Vec<(String, TrackedBinding)>,
    spreads: &mut [(TrackedBinding, Vec<String>)],
    key: String,
    binding: TrackedBinding,
) {
    for (_, excluded) in spreads.iter_mut() {
        if !excluded.contains(&key) {
            excluded.push(key.clone());
        }
    }
    fields.retain(|(existing, _)| existing != &key);
    fields.push((key, binding));
}

fn exclude_key(
    fields: &mut Vec<(String, TrackedBinding)>,
    spreads: &mut [(TrackedBinding, Vec<String>)],
    key: &str,
) {
    for (_, excluded) in spreads.iter_mut() {
        if !excluded.iter().any(|existing| existing == key) {
            excluded.push(key.to_owned());
        }
    }
    fields.retain(|(existing, _)| existing != key);
}

/// What a `const` object passes on. It is plain when the object holds nothing
/// but the transaction and literals: only then is it followed into the library.
pub(super) fn properties(
    walker: &BodyWalker<'_, '_>,
    object: &ObjectExpression<'_>,
) -> Option<Built> {
    let mut fields = Vec::new();
    let mut spreads = Vec::new();
    let mut props = Vec::new();
    let mut plain = true;
    for prop in &object.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(inner) = built(walker, &spread.argument) {
                    plain = false;
                    for (key, binding) in &inner.fields {
                        set_field(&mut fields, &mut spreads, key.clone(), binding.clone());
                    }
                    spreads.extend(inner.spreads.iter().cloned());
                    props.extend(inner.properties.iter().cloned());
                } else if let Some(tracked) = resolve_tracked_expr(walker, &spread.argument) {
                    plain = false;
                    spreads.push((tracked.clone(), Vec::new()));
                    props.push(Property::Spread(Some(tracked)));
                } else if fields.is_empty() && spreads.is_empty() {
                    plain = false;
                    props.push(Property::Spread(None));
                } else {
                    return None;
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                let key = prop.key.static_name().filter(|_| !prop.key.is_computed())?;
                let key_name = key.as_str()?.to_owned();
                let value = unwrap_ts_wrappers(&prop.value);
                if let Some(binding) = resolve_tracked_expr(walker, &prop.value) {
                    let is_ident = matches!(value, Expression::Identifier(_));
                    plain &= is_ident;
                    set_field(&mut fields, &mut spreads, key_name.clone(), binding.clone());
                    props.push(Property::Keyed(
                        Some(key_name),
                        Value::Executor {
                            binding,
                            member: matches!(value, Expression::StaticMemberExpression(_)),
                        },
                    ));
                } else if let Expression::Identifier(id) = value {
                    if id.name == "arguments" && walker.nested_fn_depth == 0 {
                        return None;
                    }
                    plain = false;
                    exclude_key(&mut fields, &mut spreads, &key_name);
                    props.push(Property::Keyed(Some(key_name), Value::Other));
                } else if matches!(
                    value,
                    Expression::StringLiteral(_)
                        | Expression::NumericLiteral(_)
                        | Expression::BooleanLiteral(_)
                        | Expression::NullLiteral(_)
                ) {
                    plain &= !matches!(value, Expression::NullLiteral(_));
                    exclude_key(&mut fields, &mut spreads, &key_name);
                    props.push(Property::Keyed(Some(key_name), Value::Literal));
                } else {
                    return None;
                }
            }
            ObjectPropertyKind::MethodProperty(_) => return None,
        }
    }
    (!fields.is_empty() || !spreads.is_empty()).then_some(Built {
        fields,
        spreads,
        properties: props,
        plain,
    })
}

fn with_excluded(mut origin: ExecutorOrigin, excluded: &[String]) -> ExecutorOrigin {
    if excluded.is_empty() {
        return origin;
    }
    match &mut origin {
        ExecutorOrigin::Param(i) => ExecutorOrigin::Rest(*i, excluded.to_vec()),
        ExecutorOrigin::Rest(_, existing) => {
            for key in excluded {
                if !existing.contains(key) {
                    existing.push(key.clone());
                }
            }
            origin
        }
        _ => origin,
    }
}

/// Passes on what an object built by an earlier `const` holds.
pub(super) fn forward_built(
    walker: &mut BodyWalker<'_, '_>,
    value: &Expression<'_>,
    index: usize,
    saw_spread: bool,
    call: &CallExpression<'_>,
    callee: &Option<HelperCallee>,
) -> bool {
    let Some(built) = built(walker, value).cloned() else {
        return false;
    };
    if saw_spread || call.optional {
        for (_, binding) in built.fields {
            walker.mark_unresolved(binding.origin, call.span);
        }
        for (binding, _) in built.spreads {
            walker.mark_unresolved(binding.origin, call.span);
        }
        return true;
    }
    for (key, binding) in built.fields {
        walker.helper.effects.push(InventoryEffect::ForwardCall {
            origin: binding.origin,
            call_span: (call.span.start, call.span.end),
            callee: callee.clone(),
            target_slot: ExecutorSlot::OptionProperty(index, key),
            passthrough_options: false,
        });
    }
    for (binding, excluded) in built.spreads {
        walker.helper.effects.push(InventoryEffect::ForwardCall {
            origin: with_excluded(binding.origin, &excluded),
            call_span: (call.span.start, call.span.end),
            callee: callee.clone(),
            target_slot: ExecutorSlot::Positional(index),
            passthrough_options: true,
        });
    }
    true
}

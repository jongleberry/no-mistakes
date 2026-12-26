use super::super::extract_model::{RetentionEvidence, RetentionValue};
use super::super::object_bindings::ObjectBindings;
use no_mistakes_rule_kernel::config::queues::JobRetentionKey;
use no_mistakes_ts_facts::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

pub(crate) fn from_expr(expr: &Expression<'_>, bindings: &ObjectBindings<'_>) -> RetentionEvidence {
    let mut active = FxHashSet::default();
    object_retention(expr, bindings, &mut active)
}

pub(crate) fn from_object(
    object: &ObjectExpression<'_>,
    bindings: &ObjectBindings<'_>,
) -> RetentionEvidence {
    from_properties(&object.properties, bindings)
}

pub(crate) fn from_properties(
    properties: &[ObjectPropertyKind<'_>],
    bindings: &ObjectBindings<'_>,
) -> RetentionEvidence {
    let mut active = FxHashSet::default();
    read_properties(properties, bindings, &mut active)
}

fn object_retention(
    expr: &Expression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> RetentionEvidence {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(object) => read_object_retention(object, bindings, active),
        Expression::Identifier(id) => {
            let Some(binding) = bindings.lookup(id.name.as_str(), id.span.start) else {
                return RetentionEvidence::unknown_all();
            };
            let Some(value) = binding.value() else {
                return RetentionEvidence::unknown_all();
            };
            if bindings.is_mutated(binding.resolve_at) || !active.insert(binding.resolve_at) {
                return RetentionEvidence::unknown_all();
            }
            let out = object_retention(value, bindings, active);
            active.remove(&binding.resolve_at);
            out
        }
        _ => RetentionEvidence::unknown_all(),
    }
}

fn read_object_retention(
    object: &ObjectExpression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> RetentionEvidence {
    read_properties(&object.properties, bindings, active)
}

fn read_properties(
    properties: &[ObjectPropertyKind<'_>],
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> RetentionEvidence {
    let mut out = RetentionEvidence::default();
    for property in properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
                    Some("removeOnComplete") => {
                        let value = classify_value(&property.value, bindings, active);
                        out.set(JobRetentionKey::RemoveOnComplete, value);
                    }
                    Some("removeOnFail") => {
                        let value = classify_value(&property.value, bindings, active);
                        out.set(JobRetentionKey::RemoveOnFail, value);
                    }
                    Some(_) => {}
                    None => out.invalidate_unset(),
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
                    Some("removeOnComplete") => {
                        out.set(JobRetentionKey::RemoveOnComplete, RetentionValue::Unknown);
                    }
                    Some("removeOnFail") => {
                        out.set(JobRetentionKey::RemoveOnFail, RetentionValue::Unknown);
                    }
                    Some(_) => {}
                    None => out.invalidate_unset(),
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let spread_ret = object_retention(&spread.argument, bindings, active);
                out.absorb(&spread_ret, false);
            }
        }
    }
    out
}

fn classify_value(
    expr: &Expression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> RetentionValue {
    match unwrap_ts_wrappers(expr) {
        Expression::BooleanLiteral(literal) => {
            if literal.value {
                RetentionValue::Bounded
            } else {
                RetentionValue::Unbounded
            }
        }
        Expression::NumericLiteral(_) => RetentionValue::Bounded,
        Expression::ObjectExpression(object) => keep::classify(object, bindings, active),
        Expression::Identifier(id) => with_const_init(
            id,
            bindings,
            active,
            classify_value,
            RetentionValue::Unknown,
        ),
        _ => RetentionValue::Unknown,
    }
}

#[path = "job_options_keep.rs"]
mod keep;

fn with_const_init<T>(
    id: &oxc_ast::ast::IdentifierReference<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
    classify: fn(&Expression<'_>, &ObjectBindings<'_>, &mut FxHashSet<u32>) -> T,
    unknown: T,
) -> T {
    let Some(binding) = bindings.lookup(id.name.as_str(), id.span.start) else {
        return unknown;
    };
    let Some(value) = binding.init else {
        return unknown;
    };
    if bindings.is_mutated(binding.resolve_at) || !active.insert(binding.resolve_at) {
        return unknown;
    }
    let result = classify(value, bindings, active);
    active.remove(&binding.resolve_at);
    result
}

#[cfg(test)]
#[path = "job_options_retention_read_tests.rs"]
mod tests;

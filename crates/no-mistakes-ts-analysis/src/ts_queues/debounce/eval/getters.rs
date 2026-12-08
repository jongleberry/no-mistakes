use super::fold::visit_spread_object;
use crate::ts_queues::debounce::DebounceEvaluator;
use oxc_ast::ast::{
    Expression, ObjectExpression, ObjectMethodKind, ObjectProperty, ObjectPropertyKind,
};
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;
use std::borrow::Cow;

pub(super) fn has_effective_getter<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    object: &ObjectExpression<'a>,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
) -> bool {
    if !object.properties.iter().any(
        |p| matches!(p, ObjectPropertyKind::MethodProperty(p) if p.kind == ObjectMethodKind::Get),
    ) {
        return false;
    }
    let mut getters = FxHashSet::default();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if let Some(key) = own_data_key(property) {
                    getters.remove(&key);
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                if property.kind == ObjectMethodKind::Get {
                    let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key)
                    else {
                        return true;
                    };
                    getters.insert(key.into_owned());
                } else if let Some(key) = method_own_key(property) {
                    getters.remove(&key);
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let mut replaced = FxHashSet::default();
                if collect_spread_keys(
                    evaluator,
                    &spread.argument,
                    spread.argument.span().start,
                    &mut replaced,
                    active,
                    budget,
                ) {
                    for key in replaced {
                        getters.remove(&key);
                    }
                }
            }
        }
    }
    !getters.is_empty()
}

// Only fresh inline object spreads guarantee own-property replacement; binding
// spreads can have keys deleted or mutated before the spread runs.
fn collect_spread_keys<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    expr: &Expression<'a>,
    at: u32,
    out: &mut FxHashSet<String>,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
) -> bool {
    visit_spread_object(
        evaluator,
        expr,
        at,
        false,
        active,
        budget,
        &mut |object, active, budget| {
            if has_effective_getter(evaluator, object, active, budget) {
                return false;
            }
            for property in &object.properties {
                match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        if let Some(key) = own_data_key(property) {
                            out.insert(key);
                        }
                    }
                    ObjectPropertyKind::MethodProperty(property) => {
                        if let Some(key) = spread_method_key(property) {
                            out.insert(key);
                        }
                    }
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        if !collect_spread_keys(
                            evaluator,
                            &spread.argument,
                            spread.argument.span().start,
                            out,
                            active,
                            budget,
                        ) {
                            return false;
                        }
                    }
                }
            }
            true
        },
    )
}

fn spread_method_key(property: &oxc_ast::ast::ObjectMethodProperty<'_>) -> Option<String> {
    (property.kind != ObjectMethodKind::Get)
        .then(|| no_mistakes_ts_facts::ast::property_key_name(&property.key))
        .flatten()
        .map(Cow::into_owned)
}

fn method_own_key(property: &oxc_ast::ast::ObjectMethodProperty<'_>) -> Option<String> {
    (property.kind == ObjectMethodKind::Method)
        .then(|| no_mistakes_ts_facts::ast::property_key_name(&property.key))
        .flatten()
        .map(Cow::into_owned)
}

// A setter preserves a getter for the same key, and a prototype initializer is not an own property.
fn own_data_key(property: &ObjectProperty<'_>) -> Option<String> {
    no_mistakes_ts_facts::ast::property_key_name(&property.key)
        .filter(|key| key != "__proto__" || property.key.is_computed() || property.shorthand)
        .map(Cow::into_owned)
}

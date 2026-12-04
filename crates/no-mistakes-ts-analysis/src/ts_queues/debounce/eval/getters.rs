use super::fold::visit_spread_object;
use crate::ts_queues::debounce::DebounceEvaluator;
use oxc_ast::ast::{
    Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind, PropertyKind,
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
    if !object
        .properties
        .iter()
        .any(|p| matches!(p, ObjectPropertyKind::ObjectProperty(p) if p.kind == PropertyKind::Get))
    {
        return false;
    }
    let mut getters = FxHashSet::default();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.kind == PropertyKind::Get {
                    let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key)
                    else {
                        return true;
                    };
                    getters.insert(key.into_owned());
                } else if let Some(key) = own_data_key(property) {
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
                        if let Some(key) = spread_own_key(property) {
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

// A setter-only spread copies an own `undefined` data property, replacing an earlier getter.
fn spread_own_key(property: &ObjectProperty<'_>) -> Option<String> {
    if property.kind == PropertyKind::Set {
        return no_mistakes_ts_facts::ast::property_key_name(&property.key).map(Cow::into_owned);
    }
    own_data_key(property)
}

// A setter preserves a getter for the same key, and a prototype initializer is not an own property.
fn own_data_key(property: &ObjectProperty<'_>) -> Option<String> {
    (property.kind == PropertyKind::Init)
        .then(|| no_mistakes_ts_facts::ast::property_key_name(&property.key))
        .flatten()
        .filter(|key| {
            key != "__proto__"
                || property.key.is_computed()
                || property.shorthand
                || property.method
        })
        .map(Cow::into_owned)
}

use super::fold::visit_spread_object;
use crate::fx::FxHashSet;
use crate::queue::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind, PropertyKind,
};
use oxc_span::GetSpan;
use std::borrow::Cow;

pub(super) fn has_effective_getter<'a>(
    visitor: &QueueVisitor<'a>,
    object: &ObjectExpression<'a>,
    prior_effect: bool,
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
    let mut tainted = prior_effect;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.kind == PropertyKind::Get {
                    let Some(key) = crate::ast::property_key_name(&property.key) else {
                        return true;
                    };
                    getters.insert(key.into_owned());
                } else if let Some(key) = own_data_key(property) {
                    getters.remove(&key);
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let mut replaced = FxHashSet::default();
                let ok = collect_spread_keys(
                    visitor,
                    &spread.argument,
                    spread.argument.span().start,
                    !tainted,
                    &mut replaced,
                    active,
                    budget,
                );
                if ok {
                    for key in replaced {
                        getters.remove(&key);
                    }
                } else {
                    tainted = true;
                }
            }
        }
    }
    !getters.is_empty()
}

fn collect_spread_keys<'a>(
    visitor: &QueueVisitor<'a>,
    expr: &Expression<'a>,
    at: u32,
    allow_bindings: bool,
    out: &mut FxHashSet<String>,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
) -> bool {
    visit_spread_object(
        visitor,
        expr,
        at,
        allow_bindings,
        active,
        budget,
        &mut |object, active, budget| {
            if has_effective_getter(visitor, object, !allow_bindings, active, budget) {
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
                            visitor,
                            &spread.argument,
                            spread.argument.span().start,
                            allow_bindings,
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
        return crate::ast::property_key_name(&property.key).map(Cow::into_owned);
    }
    own_data_key(property)
}

// A setter preserves a getter for the same key, and a prototype initializer is not an own property.
fn own_data_key(property: &ObjectProperty<'_>) -> Option<String> {
    (property.kind == PropertyKind::Init)
        .then(|| crate::ast::property_key_name(&property.key))
        .flatten()
        .filter(|key| {
            key != "__proto__"
                || property.key.is_computed()
                || property.shorthand
                || property.method
        })
        .map(Cow::into_owned)
}

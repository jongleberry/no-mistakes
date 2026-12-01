use super::{ModeState, TtlState};
use crate::queue::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKind};
use oxc_span::GetSpan;

pub(super) fn fold_dedup_object(
    visitor: &QueueVisitor<'_>,
    object: &ObjectExpression<'_>,
    mode: &mut ModeState,
    ttl: &mut TtlState,
    active: &mut crate::fx::FxHashSet<u32>,
    budget: &mut u16,
) {
    for property in &object.properties {
        if *budget == 0 {
            *mode = ModeState::Dynamic;
            *ttl = TtlState::Dynamic;
            return;
        }
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                match crate::ast::property_key_name(&property.key).as_deref() {
                    Some("mode") if property.kind != PropertyKind::Init => {
                        *mode = ModeState::Dynamic;
                    }
                    Some("ttl") if property.kind != PropertyKind::Init => {
                        *ttl = TtlState::Dynamic;
                    }
                    Some("mode") => *mode = super::eval_mode(visitor, &property.value),
                    Some("ttl") => *ttl = super::ttl::classify(visitor, &property.value),
                    Some(_) => {}
                    None => {
                        *mode = ModeState::Dynamic;
                        *ttl = TtlState::Dynamic;
                    }
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                fold_spread(
                    visitor,
                    &spread.argument,
                    spread.argument.span().start,
                    mode,
                    ttl,
                    active,
                    budget,
                );
            }
        }
    }
}

fn fold_spread(
    visitor: &QueueVisitor<'_>,
    expr: &Expression<'_>,
    at: u32,
    mode: &mut ModeState,
    ttl: &mut TtlState,
    active: &mut crate::fx::FxHashSet<u32>,
    budget: &mut u16,
) {
    if *budget == 0 {
        *mode = ModeState::Dynamic;
        *ttl = TtlState::Dynamic;
        return;
    }
    let inner = expr.get_inner_expression();
    if noop_spread(visitor, inner) {
        return;
    }
    *budget -= 1;
    match inner {
        Expression::ObjectExpression(object) if has_effective_getter(object) => {
            *mode = ModeState::Dynamic;
            *ttl = TtlState::Dynamic;
        }
        Expression::ObjectExpression(object) => {
            fold_dedup_object(visitor, object, mode, ttl, active, budget);
        }
        Expression::Identifier(id) => {
            let Some(binding) = visitor.object_bindings.lookup(id.name.as_str(), at) else {
                *mode = ModeState::Dynamic;
                *ttl = TtlState::Dynamic;
                return;
            };
            if binding
                .init
                .is_some_and(|init| noop_spread(visitor, init.get_inner_expression()))
            {
                return;
            }
            let Some(value) = binding.value() else {
                *mode = ModeState::Dynamic;
                *ttl = TtlState::Dynamic;
                return;
            };
            if !active.insert(binding.resolve_at) {
                *mode = ModeState::Dynamic;
                *ttl = TtlState::Dynamic;
                return;
            }
            fold_spread(
                visitor,
                value,
                binding.resolve_at,
                mode,
                ttl,
                active,
                budget,
            );
            active.remove(&binding.resolve_at);
        }
        _ => {
            *mode = ModeState::Dynamic;
            *ttl = TtlState::Dynamic;
        }
    }
}

fn noop_spread(visitor: &QueueVisitor<'_>, expr: &Expression<'_>) -> bool {
    matches!(expr, Expression::NullLiteral(_)) || super::unbound_undefined(visitor, expr)
}

fn has_effective_getter(object: &ObjectExpression<'_>) -> bool {
    let mut replaced = crate::fx::FxHashSet::default();
    for property in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let key = crate::ast::property_key_name(&property.key);
        if property.kind == PropertyKind::Get
            && key.as_ref().is_none_or(|key| !replaced.contains(key))
        {
            return true;
        }
        // A setter preserves a getter for the same key, and a prototype
        // initializer is not an own property.
        if let Some(key) = key.filter(|key| {
            property.kind == PropertyKind::Init
                && (key != "__proto__"
                    || property.key.is_computed()
                    || property.shorthand
                    || property.method)
        }) {
            replaced.insert(key);
        }
    }
    false
}

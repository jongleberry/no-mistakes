use super::{getters, ModeState, TtlState};
use crate::fx::FxHashSet;
use crate::queue::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKind};
use oxc_span::GetSpan;

#[derive(Default)]
pub(super) struct FoldState {
    pub(super) mode: ModeState,
    pub(super) ttl: TtlState,
    getter_effect: bool,
}

impl FoldState {
    fn set_opaque(&mut self) {
        self.mode = ModeState::Dynamic;
        self.ttl = TtlState::Dynamic;
        self.getter_effect = true;
    }
}

pub(super) fn fold_dedup_object<'a>(
    visitor: &QueueVisitor<'a>,
    object: &ObjectExpression<'a>,
    state: &mut FoldState,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
) {
    for property in &object.properties {
        if *budget == 0 {
            state.set_opaque();
            return;
        }
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                match crate::ast::property_key_name(&property.key).as_deref() {
                    Some("mode") if property.kind != PropertyKind::Init => {
                        state.mode = ModeState::Dynamic;
                    }
                    Some("ttl") if property.kind != PropertyKind::Init => {
                        state.ttl = TtlState::Dynamic;
                    }
                    Some("mode") => state.mode = super::eval_mode(visitor, &property.value),
                    Some("ttl") => state.ttl = super::ttl::classify(visitor, &property.value),
                    Some(_) => {}
                    None => state.set_opaque(),
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                fold_spread(
                    visitor,
                    &spread.argument,
                    spread.argument.span().start,
                    state,
                    active,
                    budget,
                );
            }
        }
    }
}

fn fold_spread<'a>(
    visitor: &QueueVisitor<'a>,
    expr: &Expression<'a>,
    at: u32,
    state: &mut FoldState,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
) {
    let allow_bindings = !state.getter_effect;
    let ok = visit_spread_object(
        visitor,
        expr,
        at,
        allow_bindings,
        active,
        budget,
        &mut |object, active, budget| {
            let mut getter_budget = *budget;
            if getters::has_effective_getter(
                visitor,
                object,
                state.getter_effect,
                active,
                &mut getter_budget,
            ) {
                return false;
            }
            fold_dedup_object(visitor, object, state, active, budget);
            true
        },
    );
    if !ok {
        state.set_opaque();
    }
}

pub(super) fn visit_spread_object<'a>(
    visitor: &QueueVisitor<'a>,
    expr: &Expression<'a>,
    at: u32,
    allow_bindings: bool,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
    visit: &mut impl FnMut(&ObjectExpression<'a>, &mut FxHashSet<u32>, &mut u16) -> bool,
) -> bool {
    if *budget == 0 {
        return false;
    }
    let inner = expr.get_inner_expression();
    if noop_spread(visitor, inner) {
        return true;
    }
    *budget -= 1;
    match inner {
        Expression::ObjectExpression(object) => visit(object, active, budget),
        Expression::Identifier(id) if allow_bindings => {
            let Some(binding) = visitor.object_bindings.lookup(id.name.as_str(), at) else {
                return false;
            };
            if binding
                .init
                .is_some_and(|init| noop_spread(visitor, init.get_inner_expression()))
            {
                return true;
            }
            let Some(value) = binding.value() else {
                return false;
            };
            if !active.insert(binding.resolve_at) {
                return false;
            }
            let ok = visit_spread_object(
                visitor,
                value,
                binding.resolve_at,
                allow_bindings,
                active,
                budget,
                visit,
            );
            active.remove(&binding.resolve_at);
            ok
        }
        _ => false,
    }
}

fn noop_spread(visitor: &QueueVisitor<'_>, expr: &Expression<'_>) -> bool {
    matches!(expr, Expression::NullLiteral(_)) || super::unbound_undefined(visitor, expr)
}

//! Spread-exclusion, non-executor field visiting, and fallback helpers for
//! options objects built from tracked executors.

use super::body::{BodyWalker, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::body_spread::{static_name, Later};
use super::library_built::built;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ConditionalExpression, Expression, ObjectExpression, ObjectPropertyKind, UnaryOperator,
};
use oxc_ast_visit::Visit;

pub(super) fn origin_excludes(origin: &ExecutorOrigin, key: &str) -> bool {
    matches!(origin, ExecutorOrigin::Rest(_, keys) if keys.iter().any(|k| k == key))
}

pub(super) fn spread_excludes(binding: &TrackedBinding, excluded: &[String], key: &str) -> bool {
    origin_excludes(&binding.origin, key) || excluded.iter().any(|k| k == key)
}

pub(super) fn visit_built_other_parts<'a>(
    walker: &mut BodyWalker<'a, '_>,
    object: &ObjectExpression<'a>,
) {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                if resolve_tracked_expr(walker, &p.value).is_some() {
                    continue;
                }
                if walker.query_holder(&p.value).is_some() {
                    if matches!(
                        unwrap_ts_wrappers(&p.value),
                        Expression::ObjectExpression(_)
                    ) {
                        walker.visit_other_fields(&p.value);
                    }
                    continue;
                }
                walker.visit_expression(&p.value);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if built(walker, &spread.argument).is_none()
                    && walker.module_object(&spread.argument).is_none()
                    && resolve_tracked_expr(walker, &spread.argument).is_none()
                {
                    walker.visit_expression(&spread.argument);
                }
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
}

pub(super) fn later_same_executor<'a>(
    walker: &BodyWalker<'a, '_>,
    rest: &[ObjectPropertyKind<'a>],
    key: &str,
    origin: &ExecutorOrigin,
) -> bool {
    let last = rest.iter().enumerate().rev().find_map(|(idx, prop)| {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return None;
        };
        (static_name(&p.key).as_deref() == Some(key)).then_some((idx, p))
    });
    let Some((idx, prop)) = last else {
        return false;
    };
    resolve_tracked_expr(walker, &prop.value).is_some_and(|b| b.origin == *origin)
        && walker.later(&rest[idx + 1..], key) == Later::Keeps
}

pub(super) fn is_executor_fallback<'a>(walker: &BodyWalker<'a, '_>, expr: &Expression<'a>) -> bool {
    let unshadowed_exec = |name: &str| {
        walker.ctx.executor_bindings.contains(name) && walker.lookup_binding(name).is_none()
    };
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => unshadowed_exec(id.name.as_str()),
        Expression::StaticMemberExpression(member)
            if !member.optional && member.property.name == "query" =>
        {
            matches!(
                unwrap_ts_wrappers(&member.object),
                Expression::Identifier(id) if unshadowed_exec(id.name.as_str())
            )
        }
        _ => false,
    }
}

pub(super) fn field_value<'a>(walker: &BodyWalker<'a, '_>, value: &Expression<'a>) -> Option<Held> {
    let held = walker.held(value);
    if !matches!(held, Held::Unread) {
        return Some(held);
    }
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(_)
            if built(walker, value).is_some_and(|b| b.all_executors().next().is_some()) =>
        {
            // Only `{ query: tx }` is followed as an object inside this one.
            walker.query_holder(value).map(Held::Holder)
        }
        Expression::ObjectExpression(_) => {
            Some(walker.query_holder(value).map_or(held, Held::Holder))
        }
        _ => Some(held),
    }
}

pub(super) fn resolve_tracked_conditional<'a>(
    walker: &BodyWalker<'a, '_>,
    cond: &ConditionalExpression<'a>,
) -> Option<TrackedBinding> {
    if matches!(unwrap_ts_wrappers(&cond.test), Expression::Identifier(_)) {
        for (configured, tracked) in [
            (&cond.consequent, &cond.alternate),
            (&cond.alternate, &cond.consequent),
        ] {
            if is_executor_fallback(walker, configured)
                && matches!(tracked, Expression::Identifier(_))
            {
                return resolve_tracked_expr(walker, tracked);
            }
        }
    }
    if is_executor_fallback(walker, &cond.alternate) {
        let test = resolve_tracked_expr(walker, &cond.test)?;
        let then_branch = resolve_tracked_expr(walker, &cond.consequent)?;
        return (test.origin == then_branch.origin).then_some(then_branch);
    }
    if is_executor_fallback(walker, &cond.consequent) {
        let Expression::UnaryExpression(unary) = unwrap_ts_wrappers(&cond.test) else {
            return None;
        };
        if unary.operator != UnaryOperator::LogicalNot {
            return None;
        }
        let arg = resolve_tracked_expr(walker, &unary.argument)?;
        let alt = resolve_tracked_expr(walker, &cond.alternate)?;
        return (arg.origin == alt.origin).then_some(alt);
    }
    None
}

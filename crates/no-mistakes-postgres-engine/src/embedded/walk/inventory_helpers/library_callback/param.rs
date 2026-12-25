//! Parameter checks and binding for transaction callbacks.

use super::super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::super::body_alias::resolve_tracked_expr;
use super::super::library_built::{literal, query_of, Literal, Property, Query, Value};
use super::super::model::ExecutorOrigin;
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression};
use oxc_ast_visit::Visit;

pub(super) fn is_destructured_param(pattern: &BindingPattern<'_>) -> bool {
    match pattern {
        BindingPattern::ObjectPattern(_) => true,
        BindingPattern::AssignmentPattern(assign) => is_destructured_param(&assign.left),
        _ => false,
    }
}

pub(super) fn is_non_callback_value(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::ObjectExpression(_) | Expression::ArrayExpression(_)
    ) || expr.is_literal()
        || expr.is_string_literal()
}

pub(super) fn visit_args_quiet<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    for arg in &call.arguments {
        if let Some(expr) = arg.as_expression() {
            walker.visit_quiet(expr);
        } else {
            walker.visit_argument(arg);
        }
    }
}

pub(super) fn resolve_query<'a>(walker: &BodyWalker<'a, '_>, arg: &Expression<'a>) -> Query {
    match literal(walker, arg) {
        Some(literal) => literal.query(),
        None => resolve_tracked_expr(walker, arg)
            .map_or(Query::Missing, |found| Query::One(query_of(found))),
    }
}

pub(super) fn inline_executors(
    walker: &BodyWalker<'_, '_>,
    expr: &Expression<'_>,
) -> Vec<TrackedBinding> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expr) else {
        return resolve_tracked_expr(walker, expr).into_iter().collect();
    };
    let lit = Literal::of(walker, object);
    let mut replaced = FxHashSet::default();
    let mut out = Vec::new();
    for property in lit.0.iter().rev() {
        match property {
            Property::Keyed(Some(key), value) => {
                if replaced.contains(key.as_str()) {
                    continue;
                }
                match value {
                    Value::Literal => {
                        replaced.insert(key.as_str());
                    }
                    Value::Executor { binding, .. } => {
                        out.push(binding.clone());
                        replaced.insert(key.as_str());
                    }
                    Value::Other => {}
                }
            }
            Property::Keyed(None, Value::Executor { binding, .. }) => out.push(binding.clone()),
            Property::Spread(Some(binding)) => out.push(binding.clone()),
            Property::Keyed(None, _) | Property::Spread(None) => {}
        }
    }
    out
}

pub(super) fn can_bind_param(pattern: &BindingPattern<'_>) -> bool {
    match pattern {
        BindingPattern::BindingIdentifier(_) => true,
        BindingPattern::AssignmentPattern(assign) => can_bind_param(&assign.left),
        BindingPattern::ObjectPattern(obj) => {
            obj.properties.iter().all(|prop| {
                !prop.key.is_computed()
                    && prop.key.static_name().is_some()
                    && matches!(
                        match &prop.value {
                            BindingPattern::AssignmentPattern(assign) => &assign.left,
                            other => other,
                        },
                        BindingPattern::BindingIdentifier(_)
                    )
            }) && obj
                .rest
                .as_ref()
                .is_none_or(|rest| matches!(&rest.argument, BindingPattern::BindingIdentifier(_)))
        }
        BindingPattern::ArrayPattern(_) => false,
    }
}

pub(super) fn bind_callback_param<'a>(
    walker: &mut BodyWalker<'a, '_>,
    pattern: &BindingPattern<'a>,
    binding: TrackedBinding,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            walker.bind_in_scope(
                id.name.to_string(),
                ScopeBinding::Tracked(TrackedBinding {
                    callable_only: false,
                    ..binding
                }),
            );
        }
        BindingPattern::AssignmentPattern(assign) => {
            walker.visit_expression(&assign.right);
            bind_callback_param(walker, &assign.left, binding);
        }
        BindingPattern::ObjectPattern(obj) => bind_object_param(walker, obj, binding),
        BindingPattern::ArrayPattern(_) => {}
    }
}

fn bind_object_param<'a>(
    walker: &mut BodyWalker<'a, '_>,
    obj: &oxc_ast::ast::ObjectPattern<'a>,
    binding: TrackedBinding,
) {
    let mut excluded = Vec::new();
    for prop in &obj.properties {
        let Some(key) = prop
            .key
            .static_name()
            .filter(|_| !prop.key.is_computed())
            .and_then(|name| name.as_str().map(str::to_owned))
        else {
            continue;
        };
        excluded.push(key.clone());
        let value = match &prop.value {
            BindingPattern::AssignmentPattern(assign) => {
                walker.visit_expression(&assign.right);
                &assign.left
            }
            other => other,
        };
        if let BindingPattern::BindingIdentifier(id) = value {
            let (origin, callable_only) = binding.origin.member(&key, false).unwrap_or((
                ExecutorOrigin::ParamUnmodeled(binding.origin.param_index(), Some(key)),
                false,
            ));
            walker.bind_in_scope(
                id.name.to_string(),
                ScopeBinding::Tracked(TrackedBinding {
                    origin,
                    callable_only,
                    gap: binding.gap,
                }),
            );
        }
    }
    if let Some(rest) = &obj.rest {
        if let BindingPattern::BindingIdentifier(id) = &rest.argument {
            let next = if excluded.iter().any(|k| k == "query") {
                TrackedBinding {
                    origin: ExecutorOrigin::Rest(binding.origin.param_index(), excluded),
                    callable_only: false,
                    gap: binding.gap,
                }
            } else {
                TrackedBinding {
                    callable_only: false,
                    ..binding
                }
            };
            walker.bind_in_scope(id.name.to_string(), ScopeBinding::Tracked(next));
        }
    }
}

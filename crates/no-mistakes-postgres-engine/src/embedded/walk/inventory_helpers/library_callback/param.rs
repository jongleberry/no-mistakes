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
    matches!(pattern, BindingPattern::ObjectPattern(_))
}

pub(in super::super) fn is_non_callback_value(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::ObjectExpression(_) | Expression::ArrayExpression(_)
    ) || expr.is_literal()
        || expr.is_string_literal()
}

pub(super) fn visit_args_quiet<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    for expr in call
        .arguments
        .iter()
        .filter_map(oxc_ast::ast::Argument::as_expression)
    {
        walker.visit_quiet(expr);
    }
}

pub(super) fn resolve_query<'a>(walker: &BodyWalker<'a, '_>, arg: &Expression<'a>) -> Query {
    match literal(walker, arg) {
        Some(literal) => literal.query(),
        None => resolve_tracked_expr(walker, arg)
            .map_or(Query::Missing, |found| Query::One(query_of(found))),
    }
}

pub(in super::super) fn inline_executors(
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
            Property::Keyed(None, Value::Executor { binding, .. })
            | Property::Spread(Some(binding)) => out.push(binding.clone()),
            _ => {}
        }
    }
    out
}

pub(super) fn can_bind_param(pattern: &BindingPattern<'_>) -> bool {
    match pattern {
        BindingPattern::BindingIdentifier(_) => true,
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
        _ => false,
    }
}

pub(super) fn bind_callback_param<'a>(
    walker: &mut BodyWalker<'a, '_>,
    pattern: &BindingPattern<'a>,
    binding: TrackedBinding,
) {
    if let BindingPattern::BindingIdentifier(id) = pattern {
        walker.bind_in_scope(
            id.name.to_string(),
            ScopeBinding::Tracked(TrackedBinding {
                callable_only: false,
                ..binding
            }),
        );
    } else if let BindingPattern::ObjectPattern(obj) = pattern {
        bind_object_param(walker, obj, binding);
    }
}

fn bind_object_param<'a>(
    walker: &mut BodyWalker<'a, '_>,
    obj: &oxc_ast::ast::ObjectPattern<'a>,
    binding: TrackedBinding,
) {
    let mut excluded = Vec::new();
    for prop in &obj.properties {
        if let Some(key) = prop
            .key
            .static_name()
            .filter(|_| !prop.key.is_computed())
            .and_then(|name| name.as_str().map(str::to_owned))
        {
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

pub(super) fn uses_arguments(block: &oxc_ast::ast::FunctionBody<'_>) -> bool {
    struct Finder {
        found: bool,
    }
    impl<'a> Visit<'a> for Finder {
        fn visit_identifier_reference(&mut self, it: &oxc_ast::ast::IdentifierReference<'a>) {
            if it.name == "arguments" {
                self.found = true;
            }
        }
        fn visit_function(
            &mut self,
            _: &oxc_ast::ast::Function<'a>,
            _: oxc_syntax::scope::ScopeFlags,
        ) {
        }
    }
    let mut finder = Finder { found: false };
    finder.visit_function_body(block);
    finder.found
}

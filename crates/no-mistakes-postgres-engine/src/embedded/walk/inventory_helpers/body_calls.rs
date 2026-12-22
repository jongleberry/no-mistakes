use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_expr::walk_expr;
use super::model::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};
use super::sql_literal::resolve_sql_arg;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

pub(super) fn walk_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &'a CallExpression<'a>) {
    if let Some(origin) = direct_sql_origin(walker, &call.callee) {
        let fallback_sql = call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .and_then(|arg| resolve_sql_arg(walker, arg));
        walker.helper.effects.push(InventoryEffect::DirectSql {
            origin,
            call_span: (call.span.start, call.span.end),
            line: byte_offset_to_line(walker.ctx.source, call.span.start as usize),
            fallback_sql,
        });
        walk_arg_list(walker, &call.arguments);
        return;
    }
    if matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id) if id.name == "Boolean")
        && call.arguments.len() == 1
        && call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .and_then(|expr| resolve_tracked_expr(walker, expr))
            .is_some()
    {
        return;
    }
    if is_callback_transport(walker, call) {
        if let Some(cb) = call.arguments.get(1).and_then(|arg| arg.as_expression()) {
            walk_expr(walker, cb);
        }
        return;
    }
    let callee = resolve_helper_callee(walker, &call.callee);
    let mut saw_spread = false;
    for (index, arg) in call.arguments.iter().enumerate() {
        let Some(expr) = arg.as_expression() else {
            saw_spread = true;
            if let Argument::SpreadElement(spread) = arg {
                walk_expr(walker, &spread.argument);
            }
            continue;
        };
        if let Some(tracked) = resolve_tracked_expr(walker, expr) {
            if !saw_spread && !call.optional {
                if let Some(target_callee) = callee.clone() {
                    let passthrough_options = matches!(tracked.origin, ExecutorOrigin::Param(_))
                        && !tracked.callable_only;
                    walker.helper.effects.push(InventoryEffect::ForwardCall {
                        origin: tracked.origin,
                        callee: target_callee,
                        target_slot: ExecutorSlot::Positional(index),
                        passthrough_options,
                    });
                    continue;
                }
            }
            walker.mark_unresolved(tracked.origin);
            continue;
        }
        if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expr) {
            walk_options_object(walker, obj, index, saw_spread, call.optional, &callee);
            continue;
        }
        walk_expr(walker, expr);
    }
    if callee.is_none() {
        walk_expr(walker, &call.callee);
    }
}

fn walk_options_object<'a>(
    walker: &mut BodyWalker<'a, '_>,
    obj: &'a ObjectExpression<'a>,
    arg_index: usize,
    saw_spread: bool,
    optional: bool,
    callee: &Option<HelperCallee>,
) {
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(prop) => {
                let static_key = prop
                    .key
                    .static_name()
                    .filter(|_| !prop.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned));
                if let Some(tracked) = resolve_tracked_expr(walker, &prop.value) {
                    if !saw_spread && !optional {
                        if let (Some(target_callee), Some(key)) = (callee.clone(), static_key) {
                            walker.helper.effects.push(InventoryEffect::ForwardCall {
                                origin: tracked.origin,
                                callee: target_callee,
                                target_slot: ExecutorSlot::OptionProperty(arg_index, key),
                                passthrough_options: false,
                            });
                            continue;
                        }
                    }
                    walker.mark_unresolved(tracked.origin);
                } else {
                    walk_expr(walker, &prop.value);
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => walk_expr(walker, &spread.argument),
            ObjectPropertyKind::MethodProperty(method) => {
                if let Some(body) = &method.value.body {
                    walker.walk_block_scoped(&body.statements);
                }
            }
        }
    }
}

pub(super) fn walk_arg_list<'a>(walker: &mut BodyWalker<'a, '_>, args: &'a [Argument<'a>]) {
    for arg in args {
        if let Some(expr) = arg.as_expression() {
            walk_expr(walker, expr);
        } else if let Argument::SpreadElement(spread) = arg {
            walk_expr(walker, &spread.argument);
        }
    }
}

fn direct_sql_origin(
    walker: &BodyWalker<'_, '_>,
    callee: &Expression<'_>,
) -> Option<ExecutorOrigin> {
    let callee = unwrap_ts_wrappers(callee);
    if let Some(tracked) = resolve_tracked_expr(walker, callee) {
        return Some(tracked.origin);
    }
    if let Expression::StaticMemberExpression(member) = callee {
        if !member.optional && member.property.name == "query" {
            return resolve_tracked_expr(walker, &member.object).map(|t| match t.origin {
                ExecutorOrigin::Param(idx) => ExecutorOrigin::ParamQueryMember(idx),
                other => other,
            });
        }
    }
    None
}

fn resolve_helper_callee(
    walker: &BodyWalker<'_, '_>,
    callee: &Expression<'_>,
) -> Option<HelperCallee> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => {
            if let Some(start) = walker.lookup_local_fn(id.name.as_str()) {
                return Some(HelperCallee::LocalFn(start));
            }
            (!walker.is_shadowed_non_fn(id.name.as_str()))
                .then(|| HelperCallee::Name(id.name.to_string()))
        }
        Expression::StaticMemberExpression(member) if !member.optional => {
            let Expression::Identifier(ns) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            (!walker.is_shadowed_non_fn(ns.name.as_str())
                && walker.ctx.imported_namespaces.contains(ns.name.as_str()))
            .then(|| HelperCallee::Member(ns.name.to_string(), member.property.name.to_string()))
        }
        _ => None,
    }
}

fn is_callback_transport(walker: &BodyWalker<'_, '_>, call: &CallExpression<'_>) -> bool {
    let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    call.arguments.len() == 2
        && walker.ctx.scoped_factories.contains(name.name.as_str())
        && !walker.is_shadowed_non_fn(name.name.as_str())
        && call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .and_then(|expr| resolve_tracked_expr(walker, expr))
            .is_some()
        && matches!(
            call.arguments[1].as_expression().map(unwrap_ts_wrappers),
            Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
        )
}

use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::model::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};
use super::sql_literal::resolve_sql_arg;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::{walk, Visit};

pub(super) fn walk_configured_executor_options<'a>(
    walker: &mut BodyWalker<'a, '_>,
    call: &CallExpression<'a>,
) -> bool {
    if call.optional || walker.ctx.options.executor_option_properties.is_empty() {
        return false;
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    if !walker.ctx.executor_bindings.contains(callee.name.as_str())
        || walker.lookup_binding(callee.name.as_str()).is_some()
    {
        return false;
    }
    let call_span = (call.span.start, call.span.end);
    let line = byte_offset_to_line(walker.ctx.source, call.span.start as usize);
    let fallback_sql = call
        .arguments
        .first()
        .and_then(|arg| arg.as_expression())
        .and_then(|arg| resolve_sql_arg(walker, arg));
    for (index, arg) in call.arguments.iter().enumerate() {
        let Some(expr) = arg.as_expression() else {
            walk::walk_argument(walker, arg);
            continue;
        };
        if index == 0 {
            walker.visit_expression(expr);
            continue;
        }
        if let Some(tracked) = resolve_tracked_expr(walker, expr) {
            if let ExecutorOrigin::Param(param_idx) = tracked.origin {
                if !tracked.callable_only {
                    let props = walker.ctx.options.executor_option_properties.clone();
                    for prop in props {
                        walker.helper.effects.push(InventoryEffect::DirectSql {
                            origin: ExecutorOrigin::ParamProp(param_idx, prop),
                            call_span,
                            line,
                            fallback_sql: fallback_sql.clone(),
                        });
                    }
                    continue;
                }
            }
        }
        if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expr) {
            walk_executor_option_literal(walker, obj, call_span, line, fallback_sql.as_deref());
            continue;
        }
        walker.visit_expression(expr);
    }
    true
}

fn walk_executor_option_literal<'a>(
    walker: &mut BodyWalker<'a, '_>,
    obj: &ObjectExpression<'a>,
    call_span: (u32, u32),
    line: u32,
    fallback_sql: Option<&str>,
) {
    for prop in &obj.properties {
        if let ObjectPropertyKind::ObjectProperty(prop) = prop {
            let static_key = prop
                .key
                .static_name()
                .filter(|_| !prop.key.is_computed())
                .and_then(|name| name.as_str().map(str::to_owned));
            if let (Some(key), Some(tracked)) =
                (static_key, resolve_tracked_expr(walker, &prop.value))
            {
                if walker
                    .ctx
                    .options
                    .executor_option_properties
                    .iter()
                    .any(|configured| configured == &key)
                {
                    walker.helper.effects.push(InventoryEffect::DirectSql {
                        origin: tracked.origin,
                        call_span,
                        line,
                        fallback_sql: fallback_sql.map(str::to_owned),
                    });
                    continue;
                }
            }
        }
        walk::walk_object_property_kind(walker, prop);
    }
}

pub(super) fn walk_options_object<'a>(
    walker: &mut BodyWalker<'a, '_>,
    obj: &ObjectExpression<'a>,
    arg_index: usize,
    saw_spread: bool,
    optional: bool,
    callee: &Option<HelperCallee>,
) {
    for prop in &obj.properties {
        if let ObjectPropertyKind::ObjectProperty(prop) = prop {
            if let Some(tracked) = resolve_tracked_expr(walker, &prop.value) {
                let static_key = prop
                    .key
                    .static_name()
                    .filter(|_| !prop.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned));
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
                if prop.key.is_computed() {
                    walker.visit_property_key(&prop.key);
                }
                walker.mark_unresolved(tracked.origin);
                continue;
            }
        }
        walk::walk_object_property_kind(walker, prop);
    }
}

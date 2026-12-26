use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_holder::forward_known;
use super::body_options::walk_options_object;
use super::model::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

pub(super) fn walk_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    if call.arguments.is_empty() {
        if let Some(oxc_ast::ast::MemberExpression::StaticMemberExpression(m)) =
            call.callee.get_member_expr()
        {
            if m.property.name != "query" {
                for origin in walker.tracked_origins(&m.object) {
                    walker.record_method_use(call, origin);
                }
                walker.visit_quiet(&m.object);
                return;
            }
        }
    }
    let receiver = resolve_tracked_expr(walker, &call.callee);
    if let Some(tracked) = &receiver {
        if call.arguments.is_empty()
            && matches!(&tracked.origin, ExecutorOrigin::ParamProp(_, key) if key != "query")
        {
            walker.record_method_use(call, tracked.origin.clone());
            return;
        }
        let span = (call.span.start, call.span.end);
        if let Some(first) = repeated_statement(walker, call, &tracked.origin) {
            walker.out.repeated.insert(span, first);
        }
        walker.record_direct(&call.callee, tracked.clone(), call.span);
    }
    if is_builtin_boolean_test(walker, call) {
        if let Some(expr) = call.arguments[0].as_expression() {
            walker.visit_quiet(expr);
        }
        return;
    }
    let callee = resolve_helper_callee(walker, &call.callee);
    if let Some(import @ HelperCallee::Imported(..)) = &callee {
        walker.out.imports.insert(call.span.start, import.clone());
    }
    let library = callee
        .as_ref()
        .is_some_and(|c| c.library(walker.ctx.library));
    if library
        && !matches!(&callee, Some(HelperCallee::Name(name)) if walker.ctx.executor_bindings.contains(name))
    {
        super::body_library::library_call(walker, call);
        return;
    }
    let mut saw_spread = false;
    for (index, arg) in call.arguments.iter().enumerate() {
        let Some(expr) = arg.as_expression() else {
            saw_spread = true;
            if let Argument::SpreadElement(spread) = arg {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) {
                    if walker.is_rest_name(id.name.as_str()) {
                        walker
                            .helper
                            .rest_uses
                            .push((call.span.start, call.span.end));
                    }
                }
                walker.visit_expression(&spread.argument);
            }
            continue;
        };
        let span = expr.span();
        if walker.ctx.value_uses.contains(&(span.start, span.end)) {
            walker.visit_quiet(expr);
            continue;
        }
        if let Expression::Identifier(id) = unwrap_ts_wrappers(expr) {
            if matches!(
                walker.lookup_binding(id.name.as_str()),
                Some(super::body::ScopeBinding::Statement(Some((_, span))))
                    if *span == (call.span.start, call.span.end)
            ) {
                continue;
            }
        }
        let target = (index, !saw_spread && !call.optional);
        if forward_known(walker, expr, None, target, call, &callee) {
            continue;
        }
        if let Some(tracked) = resolve_tracked_expr(walker, expr) {
            if !saw_spread && !call.optional {
                let passthrough_options = !tracked.callable_only;
                walker.helper.effects.push(InventoryEffect::ForwardCall {
                    origin: tracked.origin,
                    gap: tracked.gap,
                    call_span: (call.span.start, call.span.end),
                    callee: callee.clone(),
                    target_slot: ExecutorSlot::Positional(index),
                    passthrough_options,
                });
                continue;
            }
            walker.mark_unresolved(tracked, call.span);
            continue;
        }
        if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expr) {
            walk_options_object(walker, obj, index, saw_spread, call, &callee);
            continue;
        }
        if library {
            walker.visit_quiet(expr);
        } else {
            walker.visit_expression(expr);
        }
    }
    if receiver.is_none() && callee.is_none() {
        walker.visit_expression(&call.callee);
    }
}

fn is_builtin_boolean_test(walker: &BodyWalker<'_, '_>, call: &CallExpression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id) if id.name == "Boolean")
        && walker.lookup_binding("Boolean").is_none()
        && call.arguments.len() == 1
}

pub(super) fn resolve_helper_callee(
    walker: &BodyWalker<'_, '_>,
    callee: &Expression<'_>,
) -> Option<HelperCallee> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => {
            if let Some(super::body::ScopeBinding::Imported(callee)) =
                walker.lookup_binding(id.name.as_str())
            {
                return Some(callee.clone());
            }
            if let Some(start) = walker.lookup_local_fn(id.name.as_str()) {
                // The summaries know a function of the module by its name.
                return Some(if walker.module_level(id.name.as_str()) {
                    HelperCallee::Name(id.name.to_string())
                } else {
                    HelperCallee::LocalFn(start)
                });
            }
            (!walker.is_shadowed_non_fn(id.name.as_str()))
                .then(|| HelperCallee::Name(id.name.to_string()))
        }
        Expression::StaticMemberExpression(member) if !member.optional => {
            let Expression::Identifier(ns) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            let (name, prop) = (ns.name.as_str(), member.property.name.as_str());
            if walker.is_shadowed_non_fn(name) {
                return None;
            }
            if walker.ctx.imported_namespaces.contains(name) {
                return Some(HelperCallee::Member(name.to_owned(), prop.to_owned()));
            }
            matches!(prop, "get" | "has" | "set" | "delete")
                .then(|| HelperCallee::CollectionMethod(name.to_owned(), prop.to_owned()))
        }
        _ => None,
    }
}

// A first call through an untyped parameter conservatively invalidates a
// builder in the ordinary walk. Reuse its reading only for the same proven
// executor and a fresh const with no intervening reference.
fn repeated_statement(
    walker: &mut BodyWalker<'_, '_>,
    call: &CallExpression<'_>,
    origin: &ExecutorOrigin,
) -> Option<(u32, u32)> {
    use super::body::ScopeBinding;
    let [arg] = call.arguments.as_slice() else {
        return None;
    };
    let Expression::Identifier(id) = arg.as_expression()? else {
        return None;
    };
    let binding = walker
        .scopes
        .iter_mut()
        .rev()
        .find_map(|s| s.get_mut(id.name.as_str()))?;
    match binding {
        ScopeBinding::Statement(Some((prev, span))) if prev == origin => Some(*span),
        ScopeBinding::Statement(None) => {
            *binding =
                ScopeBinding::Statement(Some((origin.clone(), (call.span.start, call.span.end))));
            None
        }
        _ => None,
    }
}

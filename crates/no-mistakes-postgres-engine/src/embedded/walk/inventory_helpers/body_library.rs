//! A call into the configured library, inside a helper body.

use super::body::{BodyWalker, ScopeBinding};
use super::body_alias::resolve_tracked_expr;
use super::library_built::{built, literal, query_of, Query};
use super::library_copy::{copied, holds_copy};
use super::model::InventoryEffect;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, BindingIdentifier, CallExpression, Expression, FormalParameters,
    ObjectPropertyKind,
};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

pub(super) fn library_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    record_sql_passed(walker, call);
    let mut read = false;
    if let [first, second] = call.arguments.as_slice() {
        if let (Some(arg), Some(callback)) = (first.as_expression(), second.as_expression()) {
            let parts = match callback {
                Expression::ArrowFunctionExpression(arrow) => {
                    Some((&arrow.params, Ok(&arrow.body)))
                }
                Expression::FunctionExpression(function) => function
                    .body
                    .as_ref()
                    .map(|body| (&function.params, Err(body))),
                _ => None,
            };
            let parts = parts.and_then(|(params, body)| Some((only_parameter(params)?, body)));
            if let Some((id, body)) = parts {
                read = true;
                let query = match literal(walker, arg) {
                    Some(literal) => literal.query(),
                    None => resolve_tracked_expr(walker, arg)
                        .map_or(Query::Missing, |found| Query::One(query_of(found))),
                };
                match query {
                    Query::One(binding) => {
                        walker.note_opened_sql(callback.span());
                        visit_options(walker, arg);
                        walker.push_scope();
                        walker.bind_in_scope(id.name.to_string(), ScopeBinding::Tracked(binding));
                        match body {
                            Ok(body) => {
                                if let Some(expr) = body.as_expression() {
                                    walker.visit_quiet(expr);
                                } else if let ArrowFunctionBody::FunctionBody(block) = body {
                                    walker.walk_statements(&block.statements);
                                }
                            }
                            Err(block) => walker.walk_statements(&block.statements),
                        }
                        walker.pop_scope();
                        return;
                    }
                    Query::Many(bindings) => {
                        for binding in bindings {
                            walker.mark_unresolved(binding, call.span);
                        }
                    }
                    Query::Missing => {
                        for binding in copied(walker, arg) {
                            walker.mark_unresolved(binding, call.span);
                        }
                    }
                }
            }
        }
    }
    // Only a transaction whose callback is not read can run SQL nothing sees.
    let unread = !read
        && match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id) => walker.ctx.openers.contains(id.name.as_str()),
            Expression::StaticMemberExpression(member) if !member.optional => {
                matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(ns)
                    if walker.ctx.openers.contains(&format!("{}.{}", ns.name, member.property.name)))
            }
            _ => false,
        };
    for arg in &call.arguments {
        if let Some(expr) = arg.as_expression() {
            if unread {
                if let Some(built) = built(walker, expr).cloned() {
                    walker.mark_built_unresolved(&built, call.span);
                } else if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expr) {
                    for prop in &obj.properties {
                        if let ObjectPropertyKind::SpreadProperty(spread) = prop {
                            if let Some(inner) = built(walker, &spread.argument).cloned() {
                                walker.mark_built_unresolved(&inner, call.span);
                            }
                        }
                    }
                }
            }
            walker.visit_quiet(expr);
        } else {
            walker.visit_argument(arg);
        }
    }
}

/// The name that the callback of a library call gives its only parameter.
pub(super) fn callback_parameter<'b, 'a>(
    callback: &'b Expression<'a>,
) -> Option<&'b BindingIdentifier<'a>> {
    match callback {
        Expression::ArrowFunctionExpression(arrow) => only_parameter(&arrow.params),
        Expression::FunctionExpression(function) => only_parameter(&function.params),
        _ => None,
    }
}

fn only_parameter<'b, 'a>(params: &'b FormalParameters<'a>) -> Option<&'b BindingIdentifier<'a>> {
    let [param] = params.items.as_slice() else {
        return None;
    };
    param.pattern.get_binding_identifier()
}

/// The other options are still code the helper runs.
fn visit_options<'a>(walker: &mut BodyWalker<'a, '_>, options: &Expression<'a>) {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(options) else {
        return;
    };
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(p) => walker.visit_quiet(&p.value),
            ObjectPropertyKind::SpreadProperty(p) => walker.visit_quiet(&p.argument),
            ObjectPropertyKind::MethodProperty(_) => walker.visit_object_property_kind(property),
        }
    }
}

// SQL the library runs on this executor: judged when the configuration declares
// its argument, it is written at the call and every other value is an executor or
// a literal; otherwise recorded as unread.
fn record_sql_passed<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    let declared = match unwrap_ts_wrappers(&call.callee) {
        Expression::Identifier(id) => walker.ctx.library_statements.get(id.name.as_str()).copied(),
        _ => None,
    };
    let passed = super::sql_text::summarize_arguments(call, declared);
    let open = walker
        .ctx
        .sql_names
        .open(&passed, |name| match walker.lookup_binding(name) {
            Some(ScopeBinding::Tracked(_)) => true,
            Some(ScopeBinding::Options(built)) => built.all_executors().next().is_some(),
            _ => false,
        });
    if !open.possible && open.names.is_empty() {
        return;
    }
    if let Some(origins) = open
        .possible
        .then(|| super::library_sql::helper_origins(walker, call, declared.flatten()?))
        .flatten()
    {
        if holds_copy(walker, call) {
            walker.note_opened_sql(call.span);
        }
        for origin in origins {
            walker.helper.effects.push(InventoryEffect::DirectSql {
                origin,
                call_span: (call.span.start, call.span.end),
            });
        }
        return;
    }
    walker.mark_copied(call);
    let imports: Vec<_> = if open.possible {
        Vec::new()
    } else {
        open.names.into_iter().collect()
    };
    let mut executors = Vec::new();
    for argument in &call.arguments {
        let value = match argument {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            _ => argument.as_expression(),
        };
        if let Some(value) = value.filter(|value| copied(walker, value).is_empty()) {
            executors.extend(walker.executor_values(value));
        }
    }
    for (origin, _) in executors {
        walker.helper.effects.push(InventoryEffect::UnreadUse {
            origin,
            call_span: (call.span.start, call.span.end),
            value: false,
            imports: imports.clone(),
        });
    }
}

//! A call into the configured library, inside a helper body.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::model::{ExecutorOrigin, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, BindingPattern, CallExpression, Expression, ObjectExpression,
    ObjectPropertyKind,
};
use oxc_ast_visit::Visit;

pub(super) fn library_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    record_sql_passed(walker, call);
    if let [first, second] = call.arguments.as_slice() {
        if let (Some(arg), Some(callback)) = (first.as_expression(), second.as_expression()) {
            let options = match unwrap_ts_wrappers(arg) {
                Expression::ObjectExpression(object) => Some(object),
                _ => None,
            };
            let binding = match options {
                Some(object) => query_property(walker, object),
                None => named_query(walker, arg),
            };
            // A `function` callback is read for an object built once, which
            // nothing else accounts for.
            let parts = match callback {
                Expression::ArrowFunctionExpression(arrow) => {
                    Some((&arrow.params, Ok(&arrow.body)))
                }
                Expression::FunctionExpression(function) if is_built(walker, arg) => function
                    .body
                    .as_ref()
                    .map(|body| (&function.params, Err(body))),
                _ => None,
            };
            if let (Some(binding), Some((params, body))) = (binding, parts) {
                if let [BindingPattern::BindingIdentifier(id)] =
                    params.items.iter().map(|p| &p.pattern).collect::<Vec<_>>()[..]
                {
                    // The other options are still code the helper runs.
                    for property in options.iter().flat_map(|object| &object.properties) {
                        match property {
                            ObjectPropertyKind::ObjectProperty(p) => walker.visit_quiet(&p.value),
                            ObjectPropertyKind::SpreadProperty(p) => {
                                walker.visit_quiet(&p.argument);
                            }
                            ObjectPropertyKind::MethodProperty(_) => {
                                walker.visit_object_property_kind(property);
                            }
                        }
                    }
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
            }
        }
    }
    for arg in &call.arguments {
        if let Some(expr) = arg.as_expression() {
            walker.visit_quiet(expr);
        } else {
            walker.visit_argument(arg);
        }
    }
}

/// The `query` of an options object, whatever stands beside it: its own, or
/// that of an object built once that is spread into it. The later one wins.
fn query_property<'a>(
    walker: &BodyWalker<'a, '_>,
    object: &ObjectExpression<'a>,
) -> Option<TrackedBinding> {
    object
        .properties
        .iter()
        .rev()
        .find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                let name = p.key.static_name().filter(|_| !p.key.is_computed())?;
                (name.as_str() == Some("query"))
                    .then(|| resolve_tracked_expr(walker, &p.value))
                    .flatten()
            }
            ObjectPropertyKind::SpreadProperty(spread) if is_built(walker, &spread.argument) => {
                named_query(walker, &spread.argument)
            }
            _ => None,
        })
}

/// A name bound to an object built once that holds an executor.
fn is_built(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(value),
        Expression::Identifier(id)
            if matches!(walker.lookup_binding(id.name.as_str()), Some(ScopeBinding::Options(_)))
    )
}

/// The `query` of options given by name: of an object built once, its own
/// `query`, or else that of the object spread into it.
fn named_query<'a>(walker: &BodyWalker<'a, '_>, arg: &Expression<'a>) -> Option<TrackedBinding> {
    let held = match unwrap_ts_wrappers(arg) {
        Expression::Identifier(id) => walker.lookup_binding(id.name.as_str()),
        _ => None,
    };
    let Some(ScopeBinding::Options(fields)) = held else {
        return resolve_tracked_expr(walker, arg).map(query_of);
    };
    let field = |name: Option<&str>| fields.iter().find(|(key, _)| key.as_deref() == name);
    field(Some("query"))
        .map(|(_, binding)| binding.clone())
        .or_else(|| field(None).map(|(_, binding)| query_of(binding.clone())))
}

/// The `query` of an options parameter passed whole.
fn query_of(mut binding: TrackedBinding) -> TrackedBinding {
    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = binding.origin {
        binding.origin = ExecutorOrigin::ParamProp(i, "query".into());
    }
    binding
}

// The library runs the caller's SQL on this executor, and the rule does not.
fn record_sql_passed<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    let declared = match unwrap_ts_wrappers(&call.callee) {
        Expression::Identifier(id) => walker.ctx.library_statements.get(id.name.as_str()).copied(),
        _ => None,
    };
    let passed = super::sql_text::summarize_arguments(call, declared);
    let open = walker
        .ctx
        .sql_names
        .open(&passed, |name| walker.lookup_tracked(name).is_some());
    if !open.possible && open.names.is_empty() {
        return;
    }
    if let Some(origins) = open
        .possible
        .then(|| super::library_sql::helper_origins(walker, call, declared.flatten()?))
        .flatten()
    {
        for origin in origins {
            walker.helper.effects.push(InventoryEffect::DirectSql {
                origin,
                call_span: (call.span.start, call.span.end),
            });
        }
        return;
    }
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
        if let Some(value) = value {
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

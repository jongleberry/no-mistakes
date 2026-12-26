//! A call into the configured library, inside a helper body.

use super::body::{BodyWalker, ScopeBinding};
use super::library_built::built;
use super::library_callback::{inline_executors, is_non_callback_value, is_opener, try_callback};
use super::library_copy::{copied, holds_copy};
use super::model::InventoryEffect;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BindingIdentifier, CallExpression, Expression, FormalParameters, ObjectPropertyKind,
};
use oxc_ast_visit::Visit;

pub(super) fn library_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    record_sql_passed(walker, call);
    let opener = is_opener(walker, call);
    if try_callback(walker, call, opener) {
        return;
    }
    if opener {
        mark_unread_opener(walker, call);
    }
    for arg in &call.arguments {
        if let Some(expr) = arg.as_expression() {
            walker.visit_quiet(expr);
        } else {
            walker.visit_argument(arg);
        }
    }
}

fn mark_unread_opener<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    let has_callback = call.arguments.len() == 2
        && !call.arguments[1]
            .as_expression()
            .map(unwrap_ts_wrappers)
            .is_some_and(is_non_callback_value);
    for expr in call.arguments.iter().filter_map(Argument::as_expression) {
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
        if has_callback {
            for binding in inline_executors(walker, expr) {
                walker.mark_unresolved(binding, call.span);
            }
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
pub(super) fn visit_options<'a>(walker: &mut BodyWalker<'a, '_>, options: &Expression<'a>) {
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

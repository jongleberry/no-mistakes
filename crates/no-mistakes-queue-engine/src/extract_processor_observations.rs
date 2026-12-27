use super::{mark_uncertain, QueueVisitor};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, FormalParameters};
use oxc_span::GetSpan;

fn observe_name(visitor: &mut QueueVisitor<'_>, value: &Expression<'_>) {
    let value = value.get_inner_expression();
    if visitor.tracks_job_name(value) {
        visitor.workers.observations.insert(value.span().start);
    }
}

pub(crate) fn note_return(visitor: &mut QueueVisitor<'_>, value: Option<&Expression<'_>>) {
    // A nested function can return a captured name to a dispatcher.
    if visitor.function_stack.last().copied() == visitor.active_processor
        || visitor.function_stack.len() == 1
    {
        if let Some(value) = value {
            observe_name(visitor, value);
        }
    }
}

pub(crate) fn note_log(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>) {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return;
    };
    if member.property.name == "log"
        && matches!(&member.object, Expression::Identifier(id) if id.name == "console"
            && crate::extract_job_id::referenced_symbol(visitor, id).is_none())
    {
        for arg in &call.arguments {
            if let Some(value) = arg.as_expression() {
                observe_name(visitor, value);
            }
        }
    }
}

pub(crate) fn check_input(visitor: &mut QueueVisitor<'_>, params: &FormalParameters<'_>) {
    let unknown = match params.items.first().map(|param| &param.pattern) {
        None => params.rest.is_some(),
        Some(BindingPattern::BindingIdentifier(_)) => false,
        Some(BindingPattern::ObjectPattern(object)) => {
            object.rest.is_some()
                || object.properties.iter().any(|prop| {
                    prop.key.is_computed()
                        || (no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref()
                            == Some("name")
                            && !matches!(prop.value, BindingPattern::BindingIdentifier(_)))
                })
        }
        _ => true,
    };
    if unknown {
        mark_uncertain(visitor);
    }
}

use super::work::{logging, Logging};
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
    if visitor.job_frames.is_empty() {
        return;
    }
    let Some(mut kind) = logging(visitor, call) else {
        return;
    };
    for value in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
        let value = value.get_inner_expression();
        if matches!(kind, Logging::Known) {
            observe_name(visitor, value);
            if visitor.tracks_job_object(value) {
                visitor.workers.observations.insert(value.span().start);
                visitor
                    .workers
                    .work
                    .whole_job_logs
                    .extend(visitor.function_stack.last().copied());
            }
        } else if visitor.tracks_job_object(value) {
            kind = Logging::Ambiguous;
        }
    }
    visitor.workers.work.logs.insert(call.span.end, kind);
}

// Without a name filter, suppressing a whole-job escape would invent a
// wildcard worker. Concise arrows have no statement body to evaluate.
pub(crate) fn finish_logging(visitor: &mut QueueVisitor<'_>) {
    if visitor.function_stack.last().is_some_and(|id| {
        visitor.workers.work.whole_job_logs.contains(id) && !visitor.dispatch_scopes.contains(id)
    }) {
        mark_uncertain(visitor);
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

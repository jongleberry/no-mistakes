use crate::extract_model::SweepCall;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{CallExpression, Expression};

pub(crate) fn note(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>) {
    if visitor.roles.single_flight.is_empty()
        || visitor.function_stack.last().copied() != visitor.active_processor
    {
        return;
    }
    let Some(&worker) = visitor.worker_stack.last() else {
        return;
    };
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return;
    };
    if !crate::extract_job_id::is_imported_callee(visitor, &call.callee) {
        return;
    }
    if let Some(binding) = visitor
        .facts
        .imports
        .iter()
        .find(|b| b.local == id.name.as_str())
    {
        let configured = visitor
            .roles
            .single_flight
            .get(&binding.source)
            .is_some_and(|names| names.contains(&binding.imported));
        let matches_configured_name = configured
            || visitor
                .roles
                .single_flight
                .values()
                .any(|names| names.contains(&binding.imported));
        let line = crate::source::line_number(visitor.source, call.span.start);
        for label in &visitor.sweep_labels {
            visitor.facts.workers[worker].sweep_calls.push(SweepCall {
                case: label.clone(),
                line,
                module: binding.source.clone(),
                export: binding.imported.clone(),
                identity: String::new(),
                configured,
                matches_configured_name,
                origin_unresolved: false,
                unresolved_exports: Vec::new(),
            });
        }
    }
}

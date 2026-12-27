//! Collect dispatch facts in the existing queue AST pass, never from source text.
use super::extract_helpers::literal_expr;
use super::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    BinaryExpression, BindingPattern, CallExpression, ComputedMemberExpression, Expression,
    FormalParameters, IdentifierReference, StaticMemberExpression, SwitchStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::operator::BinaryOperator;
use std::collections::HashSet;

pub(super) fn visit_binary<'a>(visitor: &mut QueueVisitor<'a>, expr: &BinaryExpression<'a>) {
    if matches!(
        expr.operator,
        BinaryOperator::Equality | BinaryOperator::StrictEquality
    ) {
        for (name, value) in [(&expr.left, &expr.right), (&expr.right, &expr.left)] {
            if visitor.tracks_job_name(name) {
                if let Some(job) = literal_expr(value, &visitor.const_strings) {
                    note_job(visitor, job);
                    // The recognized name operand must not also count as dynamic dispatch.
                    visitor.visit_expression(value);
                    return;
                }
            }
        }
    }
    walk::walk_binary_expression(visitor, expr);
}

pub(super) fn note_switch(visitor: &mut QueueVisitor<'_>, stmt: &SwitchStatement<'_>) {
    if !visitor.tracks_job_name(&stmt.discriminant) {
        return;
    }
    for test in stmt.cases.iter().filter_map(|case| case.test.as_ref()) {
        if let Some(job) = literal_expr(test, &visitor.const_strings) {
            note_job(visitor, job);
        } else {
            note_dynamic(visitor);
        }
    }
}

pub(super) fn visit_member<'a>(
    visitor: &mut QueueVisitor<'a>,
    member: &StaticMemberExpression<'a>,
) {
    if visitor.tracks_job_object(&member.object) {
        if member.property.name == "name"
            && !visitor.workers.observations.contains(&member.span.start)
        {
            note_dynamic(visitor);
        }
        // A property read does not pass the whole job to another dispatcher.
        return;
    }
    walk::walk_static_member_expression(visitor, member);
}

pub(super) fn visit_computed_member<'a>(
    visitor: &mut QueueVisitor<'a>,
    member: &ComputedMemberExpression<'a>,
) {
    if visitor.tracks_job_object(&member.object) {
        // Visit the key even for a static property. It can itself use the job.
        if literal_expr(&member.expression, &visitor.const_strings).is_none_or(|key| key == "name")
        {
            note_dynamic(visitor);
        }
        visitor.visit_expression(&member.expression);
        return;
    }
    walk::walk_computed_member_expression(visitor, member);
}

pub(super) fn visit_identifier(visitor: &mut QueueVisitor<'_>, id: &IdentifierReference<'_>) {
    // A function can also access its job through the implicit arguments object.
    if id.name == "arguments"
        && (visitor.active_processor.is_some() || !visitor.job_frames.is_empty())
    {
        mark_uncertain(visitor);
    }
    if visitor.workers.observations.contains(&id.span.start) {
        return;
    }
    // Any bare reference can expose the entire job, including shorthand
    // properties, destructuring initializers and arguments to constructors.
    if visitor.job_frames.iter().any(|frame| {
        frame
            .name_idents
            .iter()
            .any(|name| name == id.name.as_str())
    }) {
        note_dynamic(visitor);
    } else if visitor
        .job_frames
        .iter()
        .any(|frame| frame.object.as_deref() == Some(id.name.as_str()))
    {
        mark_uncertain(visitor);
    }
}

fn observe_name(visitor: &mut QueueVisitor<'_>, value: &Expression<'_>) {
    let value = value.get_inner_expression();
    if visitor.tracks_job_name(value) {
        visitor.workers.observations.insert(value.span().start);
    }
}

pub(super) fn note_return(visitor: &mut QueueVisitor<'_>, value: Option<&Expression<'_>>) {
    // A nested function can return a captured name to a dispatcher.
    if visitor.function_stack.last().copied() == visitor.active_processor
        || visitor.function_stack.len() == 1
    {
        if let Some(value) = value {
            observe_name(visitor, value);
        }
    }
}

pub(super) fn note_log(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>) {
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

pub(super) fn check_input(visitor: &mut QueueVisitor<'_>, params: &FormalParameters<'_>) {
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

fn note_job(visitor: &mut QueueVisitor<'_>, job: String) {
    record_dispatch_scope(&mut visitor.dispatch_scopes, &visitor.function_stack);
    visitor.facts.referenced_jobs.push(job.clone());
    visitor.workers.note_job(job);
}

fn note_dynamic(visitor: &mut QueueVisitor<'_>) {
    record_dispatch_scope(&mut visitor.dispatch_scopes, &visitor.function_stack);
    mark_uncertain(visitor);
}

// An escape can hide dispatch, but it does not establish a second dispatching
// function that would invalidate literal cases in an imported processor.
fn mark_uncertain(visitor: &mut QueueVisitor<'_>) {
    visitor.facts.referenced_jobs_dynamic = true;
    visitor.workers.note_dynamic();
}

/// Record the innermost function that noted a job. A note outside every
/// function records nothing.
pub(super) fn record_dispatch_scope(scopes: &mut HashSet<u32>, function_stack: &[u32]) {
    if let Some(&span) = function_stack.last() {
        scopes.insert(span);
    }
}

pub(super) fn finish(visitor: &mut QueueVisitor<'_>) {
    // Several top-level callables, or notes in more than one function, cannot
    // be tied to one imported processor. A nested callback that does not note
    // a job is not one of those callables.
    if visitor.dispatch_scopes.len() > 1 || visitor.top_level_callables > 1 {
        visitor.facts.referenced_jobs.clear();
        visitor.facts.referenced_jobs_dynamic = true;
    }
    visitor.facts.referenced_jobs.sort();
    visitor.facts.referenced_jobs.dedup();
}

#[cfg(test)]
#[path = "extract_processor_tests.rs"]
mod tests;

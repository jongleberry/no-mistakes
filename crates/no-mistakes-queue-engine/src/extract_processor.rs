//! Collect dispatch facts in the existing queue AST pass, never from source text.
use super::extract_helpers::literal_expr;
use super::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    BinaryExpression, ComputedMemberExpression, Expression, IdentifierReference,
    StaticMemberExpression,
};
use oxc_ast_visit::{walk, Visit};

use oxc_syntax::operator::BinaryOperator;
use std::collections::HashSet;

pub(super) fn visit_binary<'a>(visitor: &mut QueueVisitor<'a>, expr: &BinaryExpression<'a>) {
    if note_condition(visitor, expr).is_none() {
        walk::walk_binary_expression(visitor, expr);
    }
}

/// Record the same binding-aware evidence for expressions and statement
/// branches. Only the entry guard proves a negative comparison is a filter.
pub(super) fn note_condition<'a>(
    visitor: &mut QueueVisitor<'a>,
    expr: &BinaryExpression<'a>,
) -> Option<bool> {
    let positive = matches!(
        expr.operator,
        BinaryOperator::Equality | BinaryOperator::StrictEquality
    );
    if !positive && visitor.entry_guard != Some(expr.span.start) {
        return None;
    }
    for (name, value) in [(&expr.left, &expr.right), (&expr.right, &expr.left)] {
        if visitor.tracks_job_name(name) && note_value(visitor, value, !positive) {
            visitor.visit_expression(value);
            return Some(positive);
        }
    }
    None
}

fn note_value(visitor: &mut QueueVisitor<'_>, value: &Expression<'_>, guard: bool) -> bool {
    let (job, imported) = dispatch_value(visitor, value, guard);
    if let Some(job) = job {
        note_job(visitor, job);
    } else if let Some(local) = imported {
        note_job_import(visitor, local);
    } else {
        return false;
    }
    true
}

pub(super) fn note_case(visitor: &mut QueueVisitor<'_>, test: &Expression<'_>) -> bool {
    let known = note_value(visitor, test, false);
    if !known {
        note_dynamic(visitor);
    }
    known
}

pub(super) fn visit_member<'a>(
    visitor: &mut QueueVisitor<'a>,
    member: &StaticMemberExpression<'a>,
) {
    if visitor.tracks_job_object(&member.object) {
        if member.property.name == "data" {
            visitor
                .workers
                .payload_reads
                .insert(member.span.start, visitor.function_stack.last().copied());
        }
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
        match literal_expr(&member.expression, &visitor.const_strings).as_deref() {
            Some("data") => {
                visitor
                    .workers
                    .payload_reads
                    .insert(member.span.start, visitor.function_stack.last().copied());
            }
            Some("name") | None => note_dynamic(visitor),
            _ => {}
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

#[path = "extract_processor_value.rs"]
mod value;
use value::dispatch_value;
pub(super) use value::note_string;

#[path = "extract_processor_observations.rs"]
mod observations;
pub(super) use observations::{check_input, note_log, note_return};

fn note_job(visitor: &mut QueueVisitor<'_>, job: String) {
    record_dispatch_scope(&mut visitor.dispatch_scopes, &visitor.function_stack);
    visitor.facts.referenced_jobs.push(job.clone());
    visitor.workers.note_job(job);
}

fn note_job_import(visitor: &mut QueueVisitor<'_>, local: String) {
    record_dispatch_scope(&mut visitor.dispatch_scopes, &visitor.function_stack);
    visitor.facts.referenced_job_imports.push(local.clone());
    visitor.workers.note_job_import(local);
}

fn note_dynamic(visitor: &mut QueueVisitor<'_>) {
    record_dispatch_scope(&mut visitor.dispatch_scopes, &visitor.function_stack);
    mark_uncertain(visitor);
}

// An escape can hide dispatch, but it does not establish a second dispatching
// function that would invalidate literal cases in an imported processor.
fn mark_uncertain(visitor: &mut QueueVisitor<'_>) {
    if visitor.workers.literal_depth == Some(visitor.function_stack.len()) {
        return;
    }
    visitor.facts.referenced_jobs_dynamic = true;
    visitor.workers.note_dynamic();
}

/// Record the innermost function that noted a job.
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
        visitor.facts.referenced_job_imports.clear();
        visitor.facts.referenced_jobs_dynamic = true;
    }
    visitor.facts.referenced_jobs.sort();
    visitor.facts.referenced_jobs.dedup();
    visitor.facts.referenced_job_imports.sort();
    visitor.facts.referenced_job_imports.dedup();
}

#[path = "extract_processor_if.rs"]
mod if_guards;
pub(super) use if_guards::{entry_guard, has_fallback, note_throw};

#[cfg(test)]
#[path = "extract_processor_tests.rs"]
mod tests;

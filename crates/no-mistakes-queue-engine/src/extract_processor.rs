//! Collect dispatch facts in the existing queue AST pass, never from source text.
use super::extract_helpers::{literal_expr, literal_or_import};
use super::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    BinaryExpression, ComputedMemberExpression, Expression, IdentifierReference,
    StaticMemberExpression, SwitchStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::BinaryOperator;
use std::collections::HashSet;

pub(super) fn visit_binary<'a>(visitor: &mut QueueVisitor<'a>, expr: &BinaryExpression<'a>) {
    let equality = matches!(
        expr.operator,
        BinaryOperator::Equality | BinaryOperator::StrictEquality
    );
    if equality || visitor.guarded_inequalities.contains(&expr.span.start) {
        for (name, value) in [(&expr.left, &expr.right), (&expr.right, &expr.left)] {
            if visitor.tracks_job_name(name) {
                let (job, imported) =
                    literal_or_import(value, &visitor.const_strings, &visitor.facts.string_imports);
                if let Some(job) = job {
                    note_job(visitor, job);
                    // The recognized name operand must not also count as dynamic dispatch.
                    visitor.visit_expression(value);
                    return;
                }
                if let Some(local) = imported {
                    note_job_import(visitor, local);
                    // The recognized import operand must not also count as dynamic dispatch.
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
        let (job, imported) =
            literal_or_import(test, &visitor.const_strings, &visitor.facts.string_imports);
        if let Some(job) = job {
            note_job(visitor, job);
        } else if let Some(local) = imported {
            note_job_import(visitor, local);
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
        if member.property.name == "name" {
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
    if let Expression::Identifier(object) = &member.object {
        if literal_expr(&member.expression, &visitor.const_strings).is_none_or(|key| key == "name")
            && visitor
                .job_frames
                .iter()
                .any(|frame| frame.object.as_deref() == Some(object.name.as_str()))
        {
            note_dynamic(visitor);
        }
    }
    walk::walk_computed_member_expression(visitor, member);
}

pub(super) fn visit_identifier(visitor: &mut QueueVisitor<'_>, id: &IdentifierReference<'_>) {
    // This fact belongs to imported processors, including arrows and local
    // bindings exported later. Inline worker matching has its own owner.
    if visitor
        .job_frames
        .iter()
        .any(|frame| frame.object.as_deref() == Some(id.name.as_str()))
    {
        visitor.facts.referenced_jobs_dynamic = true;
    }
    if visitor.job_frames.iter().any(|frame| {
        frame
            .name_idents
            .iter()
            .any(|name| name == id.name.as_str())
    }) {
        note_dynamic(visitor);
    }
}

fn compares_tracked_job(visitor: &QueueVisitor<'_>, expr: &BinaryExpression<'_>) -> bool {
    [(&expr.left, &expr.right), (&expr.right, &expr.left)]
        .into_iter()
        .any(|(name, value)| {
            visitor.tracks_job_name(name)
                && matches!(
                    literal_or_import(value, &visitor.const_strings, &visitor.facts.string_imports),
                    (Some(_), _) | (_, Some(_))
                )
        })
}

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
pub(super) use if_guards::visit_if;

#[cfg(test)]
#[path = "extract_processor_tests.rs"]
mod tests;

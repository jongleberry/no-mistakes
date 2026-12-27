//! Collect dispatch facts in the existing queue AST pass, never from source text.
use super::extract_helpers::{literal_expr, static_string};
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
    if equality || visitor.entry_guard == Some(expr.span.start) {
        for (name, value) in [(&expr.left, &expr.right), (&expr.right, &expr.left)] {
            if visitor.tracks_job_name(name) {
                let (job, imported) = dispatch_value(visitor, value);
                if let Some(job) = job {
                    note_job(visitor, job);
                    // The recognized name operand must not also count as dynamic dispatch.
                    visitor.visit_expression(value);
                    return;
                }
                if let Some(local) = imported.filter(|_| !equality || !visitor.imported_fallback) {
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
        let (job, imported) = dispatch_value(visitor, test);
        if let Some(job) = job {
            note_job(visitor, job);
        } else if let Some(local) = imported.filter(|_| !visitor.imported_fallback) {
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

fn dispatch_value(
    visitor: &QueueVisitor<'_>,
    expr: &Expression<'_>,
) -> (Option<String>, Option<String>) {
    let value = expr.get_inner_expression();
    let Expression::Identifier(id) = value else {
        return (static_string(value), None);
    };
    let name = id.name.as_str();
    if visitor.facts.string_imports.contains_key(name)
        && crate::extract_job_id::is_imported_callee(visitor, value)
    {
        return (None, Some(name.to_owned()));
    }
    (local_job(visitor, id), None)
}

// The processor index contains only const initializers, keyed by lexical
// binding. Bound the walk by its size so cyclic aliases stay dynamic.
fn local_job(visitor: &QueueVisitor<'_>, id: &IdentifierReference<'_>) -> Option<String> {
    let mut symbol = crate::extract_job_id::referenced_symbol(visitor, id)?;
    for _ in 0..visitor.processor_consts.len() {
        match visitor.processor_consts.get(&symbol)? {
            Expression::Identifier(next) => {
                symbol = crate::extract_job_id::referenced_symbol(visitor, next)?;
            }
            value => return static_string(value),
        }
    }
    None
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
pub(super) use if_guards::{entry_guard, has_fallback};

#[cfg(test)]
#[path = "extract_processor_tests.rs"]
mod tests;

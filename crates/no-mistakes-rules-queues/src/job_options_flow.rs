use super::super::extract_model::JobOptionEvidence;
use super::super::extract_visitor::QueueVisitor;
use super::site::{member_string, push_site};
use super::walk::read_member;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression};
use oxc_span::GetSpan;

#[path = "job_options_flow_members.rs"]
mod members;
#[path = "job_options_flow_opts.rs"]
mod opts;

pub(super) fn note_scheduler(
    visitor: &mut QueueVisitor<'_>,
    call: &CallExpression<'_>,
    binding: String,
) {
    let (job, evidence) = scheduler_template(call, &visitor.object_bindings);
    push_site(
        visitor,
        call.span().start,
        Some(binding),
        None,
        job,
        evidence,
    );
}

fn scheduler_template(
    call: &CallExpression<'_>,
    bindings: &super::super::object_bindings::ObjectBindings<'_>,
) -> (Option<String>, JobOptionEvidence) {
    let Some(arg) = call.arguments.get(2) else {
        let evidence = if call
            .arguments
            .iter()
            .any(|arg| matches!(arg, Argument::SpreadElement(_)))
        {
            JobOptionEvidence::open()
        } else {
            JobOptionEvidence::default()
        };
        return (None, evidence);
    };
    let Some(expr) = arg.as_expression() else {
        return (None, JobOptionEvidence::open());
    };
    match expr.get_inner_expression() {
        Expression::ObjectExpression(object) => (
            member_string(object, "name"),
            read_member(object, "opts", bindings).unwrap_or_default(),
        ),
        Expression::Identifier(id) => (
            None,
            JobOptionEvidence {
                member: Some("opts".to_string()),
                spreads: vec![(&**id).into()],
                ..JobOptionEvidence::default()
            },
        ),
        _ => (None, JobOptionEvidence::open()),
    }
}

pub(super) fn note_flow<'a>(visitor: &mut QueueVisitor<'a>, call: &CallExpression<'a>) {
    let Some(Expression::ObjectExpression(object)) = call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression)
    else {
        push_site(
            visitor,
            call.span().start,
            None,
            None,
            None,
            JobOptionEvidence::open(),
        );
        return;
    };
    let mut seen = FxHashSet::default();
    let mut remaining = 128u16;
    note_flow_node(visitor, object, &mut seen, &mut remaining);
}

fn note_flow_node<'a>(
    visitor: &mut QueueVisitor<'a>,
    object: &ObjectExpression<'a>,
    seen: &mut FxHashSet<u32>,
    remaining: &mut u16,
) {
    let start = object.span().start;
    if !seen.insert(start) {
        return;
    }
    if *remaining == 0 {
        crate::extract_debounce::emit_verdict(
            visitor,
            crate::extract_debounce::DebounceTtlVerdict::Abstain,
            crate::source::line_number(visitor.source, start),
            None,
        );
        push_site(visitor, start, None, None, None, JobOptionEvidence::open());
        return;
    }
    *remaining -= 1;
    let members = members::read(object, &visitor.object_bindings);
    let queue_name = members.queue_name();
    let evidence = opts::flow_opts(object, &visitor.object_bindings);
    let job = members.job();
    crate::extract_debounce::check_flow_node(visitor, object, job.clone());
    push_site(
        visitor,
        start,
        None,
        queue_name.clone(),
        job,
        evidence.unwrap_or_else(JobOptionEvidence::open),
    );
    if let Some(children) = members.children() {
        note_children(visitor, children, queue_name, seen, remaining);
    }
}

fn note_children<'a>(
    visitor: &mut QueueVisitor<'a>,
    expr: &Expression<'a>,
    queue_name: Option<String>,
    seen: &mut FxHashSet<u32>,
    remaining: &mut u16,
) {
    let expr = expr.get_inner_expression();
    let Expression::ArrayExpression(array) = expr else {
        push_site(
            visitor,
            expr.span().start,
            None,
            queue_name,
            None,
            JobOptionEvidence::open(),
        );
        return;
    };
    for element in &array.elements {
        if let Some(Expression::ObjectExpression(object)) = element
            .as_expression()
            .map(Expression::get_inner_expression)
        {
            note_flow_node(visitor, object, seen, remaining);
            continue;
        }
        let binding = element
            .as_expression()
            .map_or(members::ChildBinding::Unknown, |expr| {
                members::resolve_child_binding(expr, &visitor.object_bindings)
            });
        match binding {
            members::ChildBinding::Object(object) => {
                note_flow_node(visitor, object, seen, remaining);
            }
            members::ChildBinding::Mutated => {
                crate::extract_debounce::emit_verdict(
                    visitor,
                    crate::extract_debounce::DebounceTtlVerdict::Abstain,
                    crate::source::line_number(visitor.source, element.span().start),
                    None,
                );
                push_site(
                    visitor,
                    element.span().start,
                    None,
                    queue_name.clone(),
                    None,
                    JobOptionEvidence::open(),
                );
            }
            members::ChildBinding::Unknown => {
                push_site(
                    visitor,
                    element.span().start,
                    None,
                    queue_name.clone(),
                    None,
                    JobOptionEvidence::open(),
                );
            }
        }
    }
}

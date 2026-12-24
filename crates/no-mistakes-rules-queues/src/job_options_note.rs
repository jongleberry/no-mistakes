use super::super::extract_model::{JobOptionEvidence, ProducerBinding};
use super::super::extract_visitor::QueueVisitor;
use super::site::{evidence_at, job_at, member_string, push_site};
use super::walk::read_member;
use oxc_ast::ast::{ArrayExpressionElement, CallExpression, Expression, ObjectExpression};
use oxc_span::GetSpan;

pub(crate) fn note_call<'a>(visitor: &mut QueueVisitor<'a>, call: &CallExpression<'a>) {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return;
    };
    // Looking a receiver up indexes every binding, so skip other calls first.
    let method = member.property.name.as_str();
    match method {
        "add" | "addBulk" => {}
        "upsertJobScheduler"
            if !visitor.facts.imports.is_empty() || !visitor.namespace_imports.is_empty() => {}
        _ => return,
    }
    let at = call.span.start;
    let binding = match &member.object {
        Expression::Identifier(id) => visitor.producer_binding(id.name.as_str(), at),
        other => {
            if let Some(field) = visitor.field_binding(other) {
                field
            } else if let Some(name) = visitor.imported_member_binding(other) {
                visitor.producer_binding(&name, at)
            } else {
                return;
            }
        }
    };
    match method {
        "add"
            if matches!(
                binding,
                ProducerBinding::Local(at) if visitor.flow_bindings.contains(&at)
            ) =>
        {
            super::flow::note_flow(visitor, call);
        }
        "add" => note_add(visitor, call, binding),
        "addBulk" => note_bulk(visitor, call, binding),
        // Only `upsertJobScheduler` is left.
        _ => super::flow::note_scheduler(visitor, call, binding),
    }
}

fn note_add(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>, binding: ProducerBinding) {
    let evidence = evidence_at(call, 2, &visitor.object_bindings);
    push_site(
        visitor,
        call.span().start,
        Some(binding),
        None,
        job_at(visitor, call, 0),
        evidence,
    );
}

fn note_bulk(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>, binding: ProducerBinding) {
    let Some(Expression::ArrayExpression(array)) = call
        .arguments
        .first()
        .and_then(oxc_ast::ast::Argument::as_expression)
        .map(Expression::get_inner_expression)
    else {
        push_site(
            visitor,
            call.span().start,
            Some(binding),
            None,
            None,
            JobOptionEvidence::open(),
        );
        return;
    };
    for element in &array.elements {
        match element {
            ArrayExpressionElement::ObjectExpression(object) => {
                note_bulk_item(visitor, object, binding.clone());
            }
            ArrayExpressionElement::SpreadElement(spread) => push_site(
                visitor,
                spread.span().start,
                Some(binding.clone()),
                None,
                None,
                JobOptionEvidence::open(),
            ),
            _ => push_site(
                visitor,
                element.span().start,
                Some(binding.clone()),
                None,
                None,
                JobOptionEvidence::open(),
            ),
        }
    }
}

fn note_bulk_item(
    visitor: &mut QueueVisitor<'_>,
    object: &ObjectExpression<'_>,
    binding: ProducerBinding,
) {
    let evidence = read_member(object, "opts", &visitor.object_bindings).unwrap_or_default();
    push_site(
        visitor,
        object.span().start,
        Some(binding),
        None,
        member_string(object, "name"),
        evidence,
    );
}

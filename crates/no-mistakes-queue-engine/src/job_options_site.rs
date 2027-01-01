use super::super::extract_model::{JobOptionEvidence, JobOptionSite, ProducerBinding};
use super::super::extract_visitor::QueueVisitor;
use super::super::source::line_number;
use super::walk::read;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

pub(super) fn evidence_at(
    call: &CallExpression<'_>,
    index: usize,
    bindings: &super::super::object_bindings::ObjectBindings<'_>,
) -> JobOptionEvidence {
    if call
        .arguments
        .iter()
        .take(index + 1)
        .any(|arg| matches!(arg, Argument::SpreadElement(_)))
    {
        return JobOptionEvidence::open();
    }
    call.arguments
        .get(index)
        .and_then(Argument::as_expression)
        .map(|expr| read(expr, bindings))
        .unwrap_or_default()
}

pub(super) fn push_site(
    visitor: &mut QueueVisitor<'_>,
    start: u32,
    binding: Option<ProducerBinding>,
    queue_name: Option<String>,
    job: Option<String>,
    evidence: JobOptionEvidence,
) {
    use crate::facts::wrapper::OptionSource;
    let source = if visitor.facts.returned.is_body(start) {
        visitor.facts.returned.record_options(start, &evidence);
        OptionSource::Body
    } else {
        OptionSource::Direct
    };
    visitor.facts.job_option_sites.push(JobOptionSite {
        source,
        line: line_number(visitor.source, start),
        binding,
        queue_name,
        queue_file: None,
        declaration: None,
        ambiguous_defaults: false,
        unnamed_queue: None,
        job,
        evidence,
    });
}

pub(super) fn job_at(
    visitor: &QueueVisitor<'_>,
    call: &CallExpression<'_>,
    index: usize,
) -> Option<String> {
    call.arguments
        .get(index)
        .and_then(|arg| visitor.literal_arg(arg))
}

pub(super) fn member_expr<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
) -> Option<&'a Expression<'a>> {
    object.properties.iter().find_map(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        (no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() == Some(key))
            .then_some(&property.value)
    })
}

pub(super) fn member_string(object: &ObjectExpression<'_>, key: &str) -> Option<String> {
    member_expr(object, key).and_then(super::super::extract_helpers::static_string)
}

pub(super) fn note_add(
    visitor: &mut QueueVisitor<'_>,
    call: &CallExpression<'_>,
    binding: Option<ProducerBinding>,
) {
    let evidence = evidence_at(call, 2, &visitor.object_bindings);
    let job = binding.as_ref().and_then(|_| job_at(visitor, call, 0));
    push_site(visitor, call.span.start, binding, None, job, evidence);
}

use crate::extract_helpers::literal_or_import;
use crate::extract_model::{FileData, ProducerBinding, ProducerSite};
use crate::source::line_number;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind,
};
use oxc_span::GetSpan;
use std::{collections::HashMap, path::Path};

pub(super) fn record_enqueue(
    binding: &ProducerBinding,
    method: &str,
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &mut FileData,
    call: &CallExpression<'_>,
) {
    if matches!(method, "add" | "addAndWait" | "publish") {
        let (job, job_import) = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .map(|expr| literal_or_import(expr, consts, &facts.string_imports))
            .unwrap_or((None, None));
        let priority =
            crate::extract_priority::from_call_argument(&call.arguments, 2, &facts.const_numbers);
        let site = ProducerSite {
            file: path.to_path_buf(),
            line: line_number(source, call.span.start),
            binding: binding.clone(),
            raw_job: call.arguments.first().map(|arg| span(source, arg.span())),
            job,
            job_import,
            worker_index: None,
            ordering_key: None,
            possible: false,
            job_possible: false,
            scheduler_start: None,
            dedup_case: None,
            self_dedup: false,
            glide_only: matches!(method, "addAndWait" | "publish"),
            broadcast_publish: method == "publish",
            priority,
        };
        facts.producers.push(site);
        return;
    }
    record_bulk(binding, path, source, consts, facts, call);
}

fn record_bulk(
    binding: &ProducerBinding,
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &mut FileData,
    call: &CallExpression<'_>,
) {
    let Some(argument) = call.arguments.first() else {
        return;
    };
    let Argument::ArrayExpression(array) = argument else {
        facts.opaque_priority_bindings.insert(binding.clone());
        return;
    };
    let mut opaque = false;
    for element in &array.elements {
        if let ArrayExpressionElement::ObjectExpression(object) = element {
            if let Some(name) = effective_member(object, "name") {
                let site = job_object_site(
                    binding,
                    path,
                    source,
                    consts,
                    facts,
                    call,
                    (Some(object), Some(name)),
                );
                facts.producers.push(site);
            } else {
                opaque = true;
            }
        } else {
            opaque = true;
        }
    }
    if opaque {
        facts.opaque_priority_bindings.insert(binding.clone());
    }
}

#[path = "extract_record_flow.rs"]
mod flow;
pub(super) use flow::record_flow;
#[path = "extract_record_scheduler.rs"]
mod scheduler;
pub(crate) use scheduler::record_scheduler;

fn job_object_site(
    binding: &ProducerBinding,
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &FileData,
    call: &CallExpression<'_>,
    (object, name): (
        Option<&oxc_ast::ast::ObjectExpression<'_>>,
        Option<&Expression<'_>>,
    ),
) -> ProducerSite {
    let priority = object.map_or(crate::extract_model::EnqueuePriority::Dynamic, |object| {
        crate::extract_priority::from_job_object(object, &facts.const_numbers)
    });
    let (job, job_import) = name
        .map(|name| literal_or_import(name, consts, &facts.string_imports))
        .unwrap_or_default();
    ProducerSite {
        file: path.to_path_buf(),
        line: line_number(source, call.span.start),
        binding: binding.clone(),
        raw_job: name.map(|name| span(source, name.span())),
        job,
        job_import,
        worker_index: None,
        ordering_key: None,
        possible: false,
        job_possible: false,
        scheduler_start: None,
        dedup_case: None,
        self_dedup: false,
        glide_only: false,
        broadcast_publish: false,
        priority,
    }
}

fn effective_member<'a, 'b>(
    object: &'b oxc_ast::ast::ObjectExpression<'a>,
    key: &str,
) -> Option<&'b oxc_ast::ast::Expression<'a>> {
    for property in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
            Some(name) if name == key => return Some(&property.value),
            Some(_) => {}
            None => return None,
        }
    }
    None
}

fn span(source: &str, span: oxc_span::Span) -> String {
    no_mistakes_ts_facts::ast::span_text(source, span)
        .trim()
        .to_string()
}

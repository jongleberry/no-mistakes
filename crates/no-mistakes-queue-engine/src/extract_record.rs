use crate::extract_helpers::{literal_expr, literal_or_import};
use crate::extract_model::ProducerBinding;
use crate::extract_model::{FileData, ProducerSite};
use crate::source::line_number;
use no_mistakes_ts_facts::ast;
use oxc_ast::ast::{Argument, CallExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::HashMap;
use std::path::Path;

pub(super) fn record_enqueue(
    binding: &ProducerBinding,
    method: &str,
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &mut FileData,
    call: &CallExpression<'_>,
) {
    if matches!(method, "add" | "addAndWait") {
        let (job, job_import) = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .map(|expr| literal_or_import(expr, consts, &facts.string_imports))
            .unwrap_or((None, None));
        let priority =
            crate::extract_priority::from_call_argument(&call.arguments, 2, &facts.const_numbers);
        facts.producers.push(ProducerSite {
            file: path.to_path_buf(),
            line: line_number(source, call.span.start),
            binding: binding.clone(),
            raw_job: call.arguments.first().map(|arg| span(source, arg.span())),
            job,
            job_import,
            worker_index: None,
            ordering_key: None,
            self_dedup: false,
            priority,
        });
        return;
    }
    if method == "upsertJobScheduler" {
        if let Some(Argument::ObjectExpression(template)) = call.arguments.get(2) {
            record_bulk_item(binding, path, source, consts, facts, call, template);
        }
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
        if let oxc_ast::ast::ArrayExpressionElement::ObjectExpression(object) = element {
            let recorded = facts.producers.len();
            record_bulk_item(binding, path, source, consts, facts, call, object);
            if facts.producers.len() == recorded {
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

pub(super) fn record_flow(
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &mut FileData,
    call: &CallExpression<'_>,
) {
    let Some(Argument::ObjectExpression(root)) = call.arguments.first() else {
        return;
    };
    let mut pending = vec![root.as_ref()];
    while let Some(object) = pending.pop() {
        if let Some(oxc_ast::ast::Expression::ArrayExpression(children)) =
            effective_member(object, "children")
        {
            pending.extend(
                children
                    .elements
                    .iter()
                    .rev()
                    .filter_map(|element| match element {
                        oxc_ast::ast::ArrayExpressionElement::ObjectExpression(child) => {
                            Some(child.as_ref())
                        }
                        _ => None,
                    }),
            );
        }
        let Some(queue) =
            effective_member(object, "queueName").and_then(|expr| literal_expr(expr, consts))
        else {
            continue;
        };
        let name = effective_member(object, "name");
        let raw_job = name.map(|expr| span(source, expr.span()));
        let (job, job_import) = name
            .map(|expr| literal_or_import(expr, consts, &facts.string_imports))
            .unwrap_or_default();
        let priority = crate::extract_priority::from_job_object(object, &facts.const_numbers);
        facts.producers.push(ProducerSite {
            file: path.to_path_buf(),
            line: line_number(source, call.span.start),
            binding: ProducerBinding::Flow(queue),
            raw_job,
            job,
            job_import,
            worker_index: None,
            ordering_key: None,
            self_dedup: false,
            priority,
        });
    }
}

fn record_bulk_item(
    binding: &ProducerBinding,
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &mut FileData,
    call: &CallExpression<'_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
) {
    let priority = crate::extract_priority::from_job_object(object, &facts.const_numbers);
    let Some(name) = effective_member(object, "name") else {
        return;
    };
    let (job, job_import) = literal_or_import(name, consts, &facts.string_imports);
    facts.producers.push(ProducerSite {
        file: path.to_path_buf(),
        line: line_number(source, call.span.start),
        binding: binding.clone(),
        raw_job: Some(span(source, name.span())),
        job,
        job_import,
        worker_index: None,
        ordering_key: None,
        self_dedup: false,
        priority,
    });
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
    ast::span_text(source, span).trim().to_string()
}

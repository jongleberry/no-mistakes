use crate::extract_helpers::{literal_expr, literal_or_import};
use crate::extract_model::{FileData, ProducerBinding, ProducerSite};
use crate::source::line_number;
use no_mistakes_ts_facts::ast;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind,
};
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
        let site = ProducerSite {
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
        };
        if method == "addAndWait" {
            facts.glide_candidates.push(site);
        } else {
            facts.producers.push(site);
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
        if let ArrayExpressionElement::ObjectExpression(object) = element {
            if let Some(site) = job_object_site(binding, path, source, consts, facts, call, object)
            {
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
        if let Some(Expression::ArrayExpression(children)) = effective_member(object, "children") {
            pending.extend(
                children
                    .elements
                    .iter()
                    .rev()
                    .filter_map(|element| match element {
                        ArrayExpressionElement::ObjectExpression(child) => Some(child.as_ref()),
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

fn job_object_site(
    binding: &ProducerBinding,
    path: &Path,
    source: &str,
    consts: &HashMap<String, String>,
    facts: &FileData,
    call: &CallExpression<'_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
) -> Option<ProducerSite> {
    let priority = crate::extract_priority::from_job_object(object, &facts.const_numbers);
    let name = effective_member(object, "name")?;
    let (job, job_import) = literal_or_import(name, consts, &facts.string_imports);
    Some(ProducerSite {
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
    })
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

pub(crate) fn record_scheduler(
    visitor: &mut crate::extract_visitor::QueueVisitor<'_>,
    call: &CallExpression<'_>,
    binding: &ProducerBinding,
) {
    // A scheduler may be imported. Wait for library resolution before publishing it.
    if let Some(Argument::ObjectExpression(template)) = call.arguments.get(2) {
        let site = job_object_site(
            binding,
            visitor.path,
            visitor.source,
            &visitor.const_strings,
            &visitor.facts,
            call,
            template,
        );
        visitor.facts.glide_candidates.extend(site);
    }
}

fn span(source: &str, span: oxc_span::Span) -> String {
    ast::span_text(source, span).trim().to_string()
}

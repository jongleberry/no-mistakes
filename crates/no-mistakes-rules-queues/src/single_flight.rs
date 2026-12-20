use crate::extract::ProducerSite;
use crate::extract_visitor::QueueVisitor;
use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::JobKey;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

fn property<'a>(expr: &'a Expression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(object) = expr.get_inner_expression() else {
        return None;
    };
    for item in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            return None;
        };
        if prop.key.is_computed() {
            return None;
        }
        if prop.key.static_name()? == name {
            return Some(&prop.value);
        }
    }
    None
}

pub(crate) fn key(
    call: &CallExpression<'_>,
    index: usize,
    strings: &HashMap<String, String>,
) -> Option<String> {
    if call
        .arguments
        .iter()
        .take(index)
        .any(|a| matches!(a, Argument::SpreadElement(_)))
    {
        return None;
    }
    let ordering = property(call.arguments.get(index)?.as_expression()?, "ordering")?;
    if !matches!(property(ordering, "concurrency")?.get_inner_expression(), Expression::NumericLiteral(n) if n.value == 1.0)
    {
        return None;
    }
    crate::extract_helpers::literal_expr(property(ordering, "key")?, strings)
}

pub(crate) fn terminates(stmt: &oxc_ast::ast::Statement<'_>) -> bool {
    use oxc_ast::ast::Statement;
    match stmt {
        Statement::BreakStatement(_)
        | Statement::ContinueStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => block.body.iter().any(terminates),
        Statement::IfStatement(branch) => {
            terminates(&branch.consequent) && branch.alternate.as_ref().is_some_and(terminates)
        }
        _ => false,
    }
}

pub(crate) fn note(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>) {
    if visitor.roles.single_flight.is_empty()
        || visitor.function_stack.last().copied() != visitor.active_processor
    {
        return;
    }
    let Some(&worker) = visitor.worker_stack.last() else {
        return;
    };
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return;
    };
    if !crate::extract_job_id::is_imported_callee(visitor, &call.callee) {
        return;
    }
    if let Some(binding) = visitor
        .facts
        .imports
        .iter()
        .find(|b| b.local == id.name.as_str())
    {
        if !visitor
            .roles
            .single_flight
            .get(&binding.source)
            .is_some_and(|names| names.contains(&binding.imported))
        {
            return;
        }
        for label in &visitor.sweep_labels {
            visitor.facts.workers[worker].sweep_calls.push((
                label.clone(),
                binding.source.clone(),
                binding.imported.clone(),
            ));
        }
    }
}

fn location(root: &Path, site: &ProducerSite) -> String {
    format!("{}:{}", relative_string(root, &site.file), site.line)
}

pub(crate) fn findings(
    root: &Path,
    producers: &HashMap<JobKey, Vec<&InternalProducer>>,
    workers: &[InternalWorker],
    tests: &dyn crate::TestScopeMatcher,
) -> Vec<CheckFinding> {
    let mut groups = BTreeMap::new();
    for worker in workers {
        let path = &worker.site.file;
        if worker.site.sweep_calls.is_empty() || tests.is_match(root, path) {
            continue;
        }
        for (case, module, export) in &worker.site.sweep_calls {
            for (job, _) in worker.job_keys() {
                if case != &job.job {
                    continue;
                }
                for producer in producers.get(&job).into_iter().flatten() {
                    let site = &producer.site;
                    let Some(key) = &site.ordering_key else {
                        continue;
                    };
                    if tests.is_match(root, &site.file) {
                        continue;
                    }
                    groups
                        .entry((module, export))
                        .or_insert_with(BTreeMap::new)
                        .entry((job.queue_file.clone(), job.queue_name.clone(), key))
                        .and_modify(|prev: &mut &ProducerSite| {
                            if (&site.file, site.line) < (&prev.file, prev.line) {
                                *prev = site;
                            }
                        })
                        .or_insert(site);
                }
            }
        }
    }
    groups.into_iter().filter_map(|((module, export), sites)| {
        let mut entries = sites.into_iter();
        let ((file_a, queue_a, a), first) = entries.next()?;
        let ((file_b, queue_b, b), second) = entries.next()?;
        let left = location(root, first);
        let right = location(root, second);
        let advice = if file_a == file_b && queue_a == queue_b {
            "Use one ordering key for both enqueues."
        } else {
            "Ordering keys are scoped to one queue. Use the same queue and ordering key for both enqueues."
        };
        let message = format!(
            "{module}#{export} can run concurrently under ordering keys {a:?} at {left} and {b:?} at {right}. {advice}"
        );
        Some(CheckFinding {
            kind: "single-flight-ordering".into(),
            file: relative_string(root, &first.file),
            line: first.line,
            queue_file: None,
            queue_name: None,
            job: None,
            severity: None,
            message,
        })
    }).collect()
}

use super::span;
use crate::extract_helpers::{literal_expr, literal_or_import};
use crate::extract_model::{ProducerBinding, ProducerSite};
use crate::source::line_number;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression};
use oxc_span::GetSpan;

enum Step<'node, 'ast> {
    Enter(&'node ObjectExpression<'ast>, bool),
    Leave(u32),
}

pub(crate) fn record_flow<'a>(
    visitor: &mut crate::extract_visitor::QueueVisitor<'a>,
    call: &CallExpression<'a>,
) {
    let (path, source, consts) = (visitor.path, visitor.source, &visitor.const_strings);
    let facts = &mut visitor.facts;
    let Some(Expression::ObjectExpression(root)) = call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression)
    else {
        return;
    };
    let first = facts.producers.len();
    let mut active = FxHashSet::default();
    let mut completed = FxHashSet::default();
    let mut pending = vec![Step::Enter(root, false)];
    while let Some(step) = pending.pop() {
        let (object, inherited) = match step {
            Step::Leave(start) => {
                active.remove(&start);
                completed.insert(start);
                continue;
            }
            Step::Enter(object, inherited) => (object, inherited),
        };
        let start = object.span.start;
        if completed.contains(&start) {
            continue;
        }
        if !active.insert(start) {
            // A queue cannot submit a cyclic job tree. Only discard sites
            // from this call, leaving unrelated producers intact.
            facts.producers.truncate(first);
            return;
        }
        pending.push(Step::Leave(start));
        let members =
            crate::job_options::read_flow_members::<true>(object, &visitor.object_bindings);
        if let Some(Expression::ArrayExpression(children)) =
            members.children().map(Expression::get_inner_expression)
        {
            for element in children.elements.iter().rev() {
                if let Some(Expression::ObjectExpression(child)) = element
                    .as_expression()
                    .map(Expression::get_inner_expression)
                {
                    pending.push(Step::Enter(child, inherited || members.possible_children()));
                }
            }
        }
        let queue = members.queue_expr().and_then(|e| literal_expr(e, consts));
        let name = members.job_expr();
        let raw_job = name.map(|expr| span(source, expr.span()));
        let (job, job_import) = name
            .map(|expr| literal_or_import(expr, consts, &facts.string_imports))
            .unwrap_or_default();
        let priority = crate::extract_priority::from_job_object(object, &facts.const_numbers);
        facts.producers.push(ProducerSite {
            file: path.to_path_buf(),
            line: line_number(source, call.span.start),
            binding: queue.map_or(ProducerBinding::Unknown, ProducerBinding::Flow),
            raw_job,
            job,
            job_import,
            worker_index: None,
            ordering_key: None,
            possible: inherited || members.uncertain_identity(),
            self_dedup: false,
            priority,
        });
    }
}

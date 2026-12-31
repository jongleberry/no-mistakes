use super::span;
use crate::extract_helpers::{literal_expr, literal_or_import};
use crate::extract_model::{ProducerBinding, ProducerSite};
use crate::job_options::{resolve_child_binding, ChildBinding, FlowReader};
use crate::source::line_number;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression};
use oxc_span::GetSpan;

enum Step<'node, 'ast> {
    Enter(&'node ObjectExpression<'ast>, bool),
    Leave(u32),
    Unknown,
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
    let mut visited = FxHashMap::<u32, (bool, usize)>::default();
    let mut expanded = FxHashSet::default();
    let mut reader = FlowReader::<true>::new(&visitor.object_bindings);
    let empty = ProducerSite {
        file: path.to_path_buf(),
        line: line_number(source, call.span.start),
        binding: ProducerBinding::Unknown,
        raw_job: None,
        job: None,
        job_import: None,
        worker_index: None,
        ordering_key: None,
        possible: false,
        self_dedup: false,
        priority: crate::extract_model::EnqueuePriority::Dynamic,
    };
    let mut pending = vec![Step::Enter(root, false)];
    while let Some(step) = pending.pop() {
        let (object, inherited) = match step {
            Step::Leave(start) => {
                active.remove(&start);
                continue;
            }
            Step::Unknown => {
                facts.producers.push(empty.clone());
                continue;
            }
            Step::Enter(object, inherited) => (object, inherited),
        };
        let start = object.span.start;
        if !active.insert(start) {
            // A queue cannot submit a cyclic job tree. Only discard sites
            // from this call, leaving unrelated producers intact.
            facts.producers.truncate(first);
            return;
        }
        pending.push(Step::Leave(start));
        // An object can be reached twice, first through a possible path and
        // later through a definite one. Upgrade the same site in place.
        let previous = visited.get(&start).copied();
        if matches!(previous, Some((false, _))) || (inherited && previous.is_some()) {
            continue;
        }
        let members = reader.object(object);
        let index = previous.map_or(facts.producers.len(), |(_, index)| index);
        visited.insert(start, (inherited, index));
        if previous.is_some() {
            facts.producers[index].possible = members.uncertain_identity();
        } else {
            let queue = members.queue_expr().and_then(|e| literal_expr(e, consts));
            let name = members.job_expr();
            let raw_job = name.map(|expr| span(source, expr.span()));
            let (job, job_import) = name
                .map(|expr| literal_or_import(expr, consts, &facts.string_imports))
                .unwrap_or_default();
            let priority = crate::extract_priority::from_job_object(object, &facts.const_numbers);
            facts.producers.push(ProducerSite {
                binding: queue.map_or(ProducerBinding::Unknown, ProducerBinding::Flow),
                raw_job,
                job,
                job_import,
                possible: inherited || members.uncertain_identity(),
                priority,
                ..empty.clone()
            });
        }
        let Some(children) = members.children().map(Expression::get_inner_expression) else {
            continue;
        };
        let possible = inherited || members.possible_children();
        // A shared array may be spread into many parents. Expand its elements
        // at most once per certainty, regardless of the number of paths.
        // Re-entering an array on the active path is a cycle, even when
        // different object spreads supplied it. Check before deduplication.
        let child_start = children.span().start;
        if !active.insert(child_start) {
            facts.producers.truncate(first);
            return;
        }
        pending.push(Step::Leave(child_start));
        if !expanded.insert((child_start, possible)) {
            continue;
        }
        let Expression::ArrayExpression(array) = children else {
            pending.push(Step::Unknown);
            continue;
        };
        for element in array.elements.iter().rev() {
            let child = match element
                .as_expression()
                .map(Expression::get_inner_expression)
            {
                Some(Expression::ObjectExpression(child)) => Step::Enter(child, possible),
                Some(expr) => match resolve_child_binding(expr, &visitor.object_bindings) {
                    ChildBinding::Object(child) => Step::Enter(child, possible),
                    ChildBinding::Unknown | ChildBinding::Mutated => Step::Unknown,
                },
                None => Step::Unknown,
            };
            pending.push(child);
        }
    }
}

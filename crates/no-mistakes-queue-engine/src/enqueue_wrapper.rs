use super::extract_job_id::referenced_symbol;
use super::extract_model::wrapper::{Name, Queue, Target, WrapperSite};
use super::extract_model::{JobOptionSite, ProducerBinding};
use super::extract_visitor::QueueVisitor;
use super::source::line_number;
use no_mistakes_rule_kernel::config::queues::EnqueueFactory;
use oxc_ast::ast::{CallExpression, Expression};

mod factories;
mod mutations;
mod options;
pub(crate) use mutations::Mutations;
mod resolve;
pub(crate) mod returned;
mod selection;
pub(crate) use selection::closed_property;
mod targets;

pub use factories::needs_scoping;
pub(crate) use factories::{collect_exports, factories, Factories};
pub(crate) use resolve::resolve;
use selection::{const_value, Selected};

pub(crate) fn note_call<'a>(visitor: &mut QueueVisitor<'a>, call: &'a CallExpression<'a>) {
    let imported = returned::senders::note(visitor, call);
    if visitor.wrapper_factories.is_empty() && (imported || !visitor.facts.returned.enabled) {
        return;
    }
    let (factory, role) = if let Some(role) = role_for(visitor, call) {
        if role.options_on_returned_call.is_some() {
            return;
        }
        (call, role)
    } else {
        let factory = match call.callee.get_inner_expression() {
            Expression::CallExpression(factory) => factory,
            Expression::Identifier(_) => {
                let Some(Expression::CallExpression(factory)) = const_value(visitor, &call.callee)
                else {
                    return;
                };
                factory
            }
            _ => return,
        };
        let Some(role) = role_for(visitor, factory) else {
            if visitor.facts.returned.enabled {
                returned::capture(visitor, factory, Some(call), None);
            }
            return;
        };
        if role.options_on_returned_call.is_none() {
            return;
        }
        (factory.as_ref(), role)
    };
    let (target, raw_job) = targets::targets(visitor, factory, role);
    let layers = [
        Selected::select(visitor, factory, role.defaults.as_ref()),
        Selected::select(visitor, factory, role.options.as_ref()),
        role.options_on_returned_call
            .map_or(Selected::Missing, |index| Selected::argument(call, index)),
    ];
    record(visitor, call, target, raw_job, &layers);
}

fn record<'a>(
    visitor: &mut QueueVisitor<'a>,
    call: &'a CallExpression<'a>,
    target: Target,
    raw_job: String,
    layers: &[Selected<'a>],
) {
    let line = line_number(visitor.source, call.span.start);
    let options = options::evidence(visitor, layers);
    let priority = options::priority(visitor, layers);
    let (dedup, checks, dedup_abstained) = options::dedup(visitor, layers, line);
    if dedup_abstained {
        let binding = match &target.queue {
            Queue::Binding(binding) => binding.clone(),
            _ => ProducerBinding::Unknown,
        };
        visitor.hold_imported_notes(&binding, |visitor| {
            visitor.facts.debounce_ttl_abstentions.push(line);
        });
    }
    let wrapper = visitor.facts.enqueue_wrappers.len();
    let job_id = options::effective_property(visitor, layers, "jobId").expr();
    visitor.facts.enqueue_wrappers.push(WrapperSite {
        library: None,
        tokens: Vec::new(),
        target,
        options: JobOptionSite {
            source: crate::facts::wrapper::OptionSource::Direct,
            line,
            binding: None,
            queue_name: None,
            queue_file: None,
            declaration: None,
            ambiguous_defaults: false,
            unnamed_queue: None,
            job: None,
            evidence: options,
        },
        checks,
        worker_index: None,
        raw_job,
        priority,
        ordering_key: None,
        dedup: dedup || job_id.is_some_and(|expr| visitor.tracks_job_token(expr)),
        current_case: visitor.current_case.clone(),
    });
    visitor.workers.own_wrapper(wrapper);
    if let Some(job_id) = job_id {
        super::extract_job_id::note_wrapper_options(visitor, wrapper, job_id);
    }
}

fn role_for<'a>(
    visitor: &QueueVisitor<'a>,
    call: &CallExpression<'_>,
) -> Option<&'a EnqueueFactory> {
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return None;
    };
    visitor
        .wrapper_factories
        .get(&referenced_symbol(visitor, id)?)
        .copied()
}

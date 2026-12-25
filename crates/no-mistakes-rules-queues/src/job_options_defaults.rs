use super::super::extract_model::{
    FactoryArgOptions, FactoryCallRef, JobOptionEvidence, ProducerBinding, QueueDefaultOptions,
};
use super::super::extract_visitor::QueueVisitor;
use super::super::source::line_number;
use super::site::{evidence_at, push_site};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

#[path = "job_options_default_read.rs"]
mod read;
pub(super) use read::{option_keys_evidence, queue_defaults_with_flag};

pub(crate) fn note_factory_defaults<'a>(
    visitor: &mut QueueVisitor<'a>,
    declaration: u32,
    callee: &str,
    queue_name: Option<&str>,
    name_index: usize,
    call: &CallExpression<'a>,
) {
    let line = line_number(visitor.source, call.span().start);
    let mut recorded = blank(declaration, line, queue_name.map(str::to_string));
    for (index, arg) in call.arguments.iter().enumerate() {
        if index == name_index {
            continue;
        }
        note_options_argument(visitor, arg, line, &mut recorded);
    }
    record_factory_call(
        visitor,
        declaration,
        false,
        callee,
        call,
        recorded.evidence.clone(),
    );
    visitor.facts.queue_defaults.push(recorded);
}

pub(crate) fn note_unnamed_factory(
    visitor: &mut QueueVisitor<'_>,
    declaration: u32,
    callee: &str,
    name_index: usize,
    call: &CallExpression<'_>,
) {
    let evidence = read::factory_defaults(call, name_index, &visitor.object_bindings);
    record_factory_call(visitor, declaration, true, callee, call, evidence.clone());
    let queues = &mut visitor.facts.unnamed_factory_queues;
    queues.insert(declaration, evidence);
}

fn record_factory_call(
    visitor: &mut QueueVisitor<'_>,
    declaration: u32,
    unnamed: bool,
    callee: &str,
    call: &CallExpression<'_>,
    call_evidence: JobOptionEvidence,
) {
    let mut has_spread_arg = false;
    let mut arg_options = Vec::new();
    // The argument at the name position counts too: it can be one object that
    // holds the name and the options.
    for (index, arg) in call.arguments.iter().enumerate() {
        let option = match arg.as_expression() {
            None => {
                has_spread_arg = true;
                FactoryArgOptions::Open
            }
            Some(expr) => match expr.get_inner_expression() {
                Expression::Identifier(id) if id.name == "undefined" => FactoryArgOptions::Absent,
                // `null` does not bring in the default of the parameter.
                Expression::NullLiteral(_) | Expression::StringLiteral(_) => {
                    FactoryArgOptions::NonOptions
                }
                _ => {
                    let (sets_defaults, evidence) =
                        read::queue_defaults_with_flag(expr, &visitor.object_bindings);
                    FactoryArgOptions::Options {
                        sets_defaults,
                        evidence,
                    }
                }
            },
        };
        arg_options.push((index, option));
    }
    visitor.facts.factory_defaults.calls.push(FactoryCallRef {
        declaration,
        unnamed,
        callee: callee.to_string(),
        has_spread_arg,
        arg_options,
        call_evidence,
    });
}

pub(crate) fn note_constructed_defaults<'a>(
    visitor: &mut QueueVisitor<'a>,
    declaration: u32,
    new_expr: &oxc_ast::ast::NewExpression<'a>,
) {
    let recorded = constructed(visitor, declaration, new_expr);
    visitor.facts.queue_defaults.push(recorded);
}

/// Defaults of a queue that no variable or field owns. No declaration has the
/// offset of a `new` expression as its id.
pub(crate) fn note_unbound_defaults<'a>(
    visitor: &mut QueueVisitor<'a>,
    new_expr: &oxc_ast::ast::NewExpression<'a>,
) {
    let recorded = constructed(visitor, new_expr.span().start, new_expr);
    visitor.facts.class_fields.unbound_defaults.push(recorded);
}

fn constructed<'a>(
    visitor: &mut QueueVisitor<'a>,
    declaration: u32,
    new_expr: &oxc_ast::ast::NewExpression<'a>,
) -> QueueDefaultOptions {
    let line = line_number(visitor.source, new_expr.span().start);
    let queue_name = new_expr.arguments.first().and_then(|arg| {
        // A field is bound after the walk, so its name is read in its own scope.
        if declaration & crate::class_fields::FIELD_ID != 0 {
            visitor.declared_queue_name(arg, declaration).0
        } else {
            visitor.literal_arg(arg)
        }
    });
    let mut recorded = blank(declaration, line, queue_name);
    if let Some(arg) = queue_options_argument(new_expr) {
        note_options_argument(visitor, arg, line, &mut recorded);
    }
    recorded
}

/// The argument of `new Queue(...)` that holds the options. In `new Queue(...args)`
/// the spread can bring them.
pub(super) fn queue_options_argument<'e, 'a>(
    new_expr: &'e oxc_ast::ast::NewExpression<'a>,
) -> Option<&'e Argument<'a>> {
    let spread = new_expr.arguments.first().filter(|arg| arg.is_spread());
    spread.or_else(|| new_expr.arguments.get(1))
}

pub(crate) fn note_argument_options(
    visitor: &mut QueueVisitor<'_>,
    binding: ProducerBinding,
    job: &Option<String>,
    call: &CallExpression<'_>,
    index: Option<usize>,
) {
    push_site(
        visitor,
        call.span().start,
        Some(binding),
        None,
        job.clone(),
        index.map_or_else(JobOptionEvidence::default, |index| {
            evidence_at(call, index, &visitor.object_bindings)
        }),
    );
}

fn blank(declaration: u32, line: usize, queue_name: Option<String>) -> QueueDefaultOptions {
    QueueDefaultOptions {
        declaration,
        line,
        queue_name,
        evidence: JobOptionEvidence::default(),
    }
}

fn note_options_argument<'a>(
    visitor: &mut QueueVisitor<'a>,
    arg: &Argument<'a>,
    line: usize,
    recorded: &mut QueueDefaultOptions,
) {
    let Some(expr) = arg.as_expression() else {
        recorded.evidence = JobOptionEvidence::open();
        crate::extract_debounce::emit_verdict(
            visitor,
            crate::extract_debounce::DebounceTtlVerdict::Abstain,
            line,
            None,
        );
        return;
    };
    if !matches!(expr.get_inner_expression(), Expression::StringLiteral(_)) {
        recorded.evidence = read::queue_defaults_with_flag(expr, &visitor.object_bindings).1;
        crate::extract_debounce::check_queue_options(visitor, expr, line);
    }
}

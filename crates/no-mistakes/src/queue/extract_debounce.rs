use crate::queue::extract_model::LocalCheck;
use crate::queue::extract_visitor::QueueVisitor;
use crate::queue::source::line_number;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression};

#[path = "extract_debounce_bulk.rs"]
mod bulk;
use no_mistakes_ts_analysis::ts_queues::debounce::DebounceEvaluator;
pub(in crate::queue) use no_mistakes_ts_analysis::ts_queues::debounce::DebounceTtlVerdict;

pub(in crate::queue) const DEBOUNCE_TTL_KIND: &str = "debounce-ttl";
pub(in crate::queue) const DEBOUNCE_TTL_MESSAGE: &str =
    "deduplication ttl is ignored when mode is debounce";
pub(in crate::queue) const DEBOUNCE_TTL_ABSTENTION: &str =
    "debounce-ttl was not judged because deduplication options are not statically known";

pub(in crate::queue) fn check_options_expr<'a>(
    visitor: &mut QueueVisitor<'a>,
    expr: &Expression<'a>,
    line: usize,
    job: Option<String>,
) {
    let verdict = evaluator(visitor).options(expr);
    emit_verdict(visitor, verdict, line, job);
}

pub(in crate::queue) fn check_dedup_value<'a>(
    visitor: &QueueVisitor<'a>,
    expr: &Expression<'a>,
) -> DebounceTtlVerdict {
    evaluator(visitor).dedup(expr)
}

pub(in crate::queue) fn check_bulk_call<'a>(
    visitor: &mut QueueVisitor<'a>,
    call: &CallExpression<'a>,
) {
    bulk::check(visitor, call);
}

pub(in crate::queue) fn check_flow_node<'a>(
    visitor: &mut QueueVisitor<'a>,
    object: &ObjectExpression<'a>,
    job: Option<String>,
) {
    check_opts_member(
        visitor,
        object,
        line_number(visitor.source, object.span.start),
        job,
    );
}

pub(in crate::queue) fn check_queue_options<'a>(
    visitor: &mut QueueVisitor<'a>,
    expr: &Expression<'a>,
    line: usize,
) {
    if let Some(verdict) = evaluator(visitor).queue_options(expr) {
        emit_verdict(visitor, verdict, line, None);
    }
}

fn check_opts_member<'a>(
    visitor: &mut QueueVisitor<'a>,
    object: &ObjectExpression<'a>,
    line: usize,
    job: Option<String>,
) {
    if let Some(verdict) = evaluator(visitor).job_options(object) {
        emit_verdict(visitor, verdict, line, job);
    }
}

fn evaluator<'a, 'v>(visitor: &'v QueueVisitor<'a>) -> DebounceEvaluator<'a, 'v> {
    DebounceEvaluator {
        object_bindings: &visitor.object_bindings,
        const_strings: &visitor.const_strings,
        scoping: visitor.scoping,
        job_frames: &visitor.job_frames,
    }
}

pub(in crate::queue) fn emit_verdict(
    visitor: &mut QueueVisitor<'_>,
    verdict: DebounceTtlVerdict,
    line: usize,
    job: Option<String>,
) {
    match verdict {
        DebounceTtlVerdict::Clean => {}
        DebounceTtlVerdict::Finding => {
            visitor.facts.checks.push(LocalCheck {
                line,
                kind: DEBOUNCE_TTL_KIND.to_string(),
                job,
                message: DEBOUNCE_TTL_MESSAGE.to_string(),
            });
        }
        DebounceTtlVerdict::Abstain => {
            visitor.facts.debounce_ttl_abstentions.push(line);
        }
    }
}

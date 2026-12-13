use super::members::extract_member_from_expr;
use super::DebounceTtlVerdict;
use crate::ts_queues::debounce::DebounceEvaluator;
use crate::ts_queues::values::tracks_job_token;
use oxc_ast::ast::{Expression, UnaryOperator};
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;

mod fold;
mod getters;
mod mode;
mod ttl;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ModeState {
    #[default]
    Absent,
    Debounce,
    Other,
    Dynamic,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TtlState {
    #[default]
    Absent,
    Present,
    Dynamic,
}

pub(super) fn eval_options<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    expr: &Expression<'a>,
    at: u32,
    active: &mut FxHashSet<u32>,
) -> DebounceTtlVerdict {
    if is_known_absent_options(evaluator, expr, at, 0) {
        return DebounceTtlVerdict::Clean;
    }
    match extract_member_from_expr(
        expr,
        at,
        "deduplication",
        evaluator.object_bindings,
        active,
        &mut 32,
    ) {
        super::members::MemberLookup::Absent => DebounceTtlVerdict::Clean,
        super::members::MemberLookup::Unknown => DebounceTtlVerdict::Abstain,
        super::members::MemberLookup::Found(dedup) => eval_dedup_expr(
            evaluator,
            dedup,
            dedup.span().start,
            &mut FxHashSet::default(),
            &mut 64,
        ),
    }
}

pub(super) fn is_known_absent_options<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    expr: &Expression<'a>,
    at: u32,
    depth: u8,
) -> bool {
    if depth > 8 {
        return false;
    }
    let inner = expr.get_inner_expression();
    if unbound_undefined(evaluator, inner) || matches!(inner, Expression::NullLiteral(_)) {
        return true;
    }
    let Expression::Identifier(id) = inner else {
        return false;
    };
    let Some((init, resolve_at)) = mode::immutable_const_init(evaluator, id, at) else {
        return false;
    };
    is_known_absent_options(evaluator, init, resolve_at, depth + 1)
}

pub(super) fn eval_dedup_expr<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    expr: &Expression<'a>,
    at: u32,
    active: &mut FxHashSet<u32>,
    budget: &mut u16,
) -> DebounceTtlVerdict {
    let inner = expr.get_inner_expression();
    if is_non_object_literal_or_token(evaluator, inner) {
        return DebounceTtlVerdict::Clean;
    }
    match inner {
        Expression::ObjectExpression(object) => {
            let mut state = fold::FoldState::default();
            let mut fold_budget = 32u16;
            fold::fold_dedup_object(evaluator, object, &mut state, active, &mut fold_budget);
            verdict(state.mode, state.ttl)
        }
        Expression::Identifier(id) => {
            if *budget == 0 {
                return DebounceTtlVerdict::Abstain;
            }
            *budget -= 1;
            let Some(binding) = evaluator.object_bindings.lookup(id.name.as_str(), at) else {
                return DebounceTtlVerdict::Abstain;
            };
            if evaluator.object_bindings.is_mutated(binding.resolve_at) {
                return DebounceTtlVerdict::Abstain;
            }
            let Some(init) = binding.init else {
                return DebounceTtlVerdict::Abstain;
            };
            if !active.insert(binding.resolve_at) {
                return DebounceTtlVerdict::Abstain;
            }
            let out = eval_dedup_expr(evaluator, init, binding.resolve_at, active, budget);
            active.remove(&binding.resolve_at);
            out
        }
        _ => DebounceTtlVerdict::Abstain,
    }
}

fn eval_mode(evaluator: &DebounceEvaluator<'_, '_>, expr: &Expression<'_>) -> ModeState {
    mode::eval_mode(evaluator, expr)
}

pub(super) fn unbound_undefined(
    evaluator: &DebounceEvaluator<'_, '_>,
    expr: &Expression<'_>,
) -> bool {
    match expr.get_inner_expression() {
        Expression::Identifier(id) if id.name == "undefined" => {
            evaluator.referenced_symbol(id).is_none()
        }
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::Void,
        _ => false,
    }
}

fn is_non_object_literal_or_token(
    evaluator: &DebounceEvaluator<'_, '_>,
    expr: &Expression<'_>,
) -> bool {
    tracks_job_token(evaluator.job_frames, expr)
        || unbound_undefined(evaluator, expr)
        || matches!(
            expr,
            Expression::StringLiteral(_)
                | Expression::TemplateLiteral(_)
                | Expression::NumericLiteral(_)
                | Expression::BooleanLiteral(_)
                | Expression::NullLiteral(_)
        )
}

fn verdict(mode: ModeState, ttl: TtlState) -> DebounceTtlVerdict {
    match (mode, ttl) {
        (ModeState::Debounce, TtlState::Present) => DebounceTtlVerdict::Finding,
        (ModeState::Debounce, TtlState::Dynamic)
        | (ModeState::Dynamic, TtlState::Present | TtlState::Dynamic) => {
            DebounceTtlVerdict::Abstain
        }
        _ => DebounceTtlVerdict::Clean,
    }
}

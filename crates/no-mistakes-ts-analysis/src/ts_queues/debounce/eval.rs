use super::members::extract_member_from_expr;
use super::DebounceTtlVerdict;
use crate::ts_queues::debounce::DebounceEvaluator;
use crate::ts_queues::values::{literal_expr, tracks_job_token};
use oxc_ast::ast::{Expression, UnaryOperator};
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;

mod fold;
mod getters;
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
        ),
    }
}

pub(super) fn eval_dedup_expr<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    expr: &Expression<'a>,
    at: u32,
    active: &mut FxHashSet<u32>,
) -> DebounceTtlVerdict {
    let inner = expr.get_inner_expression();
    if is_non_object_literal_or_token(evaluator, inner) {
        return DebounceTtlVerdict::Clean;
    }
    match inner {
        Expression::ObjectExpression(object) => {
            let mut state = fold::FoldState::default();
            let mut budget = 32u16;
            fold::fold_dedup_object(evaluator, object, &mut state, active, &mut budget);
            verdict(state.mode, state.ttl)
        }
        Expression::Identifier(id) => {
            let Some(binding) = evaluator.object_bindings.lookup(id.name.as_str(), at) else {
                return DebounceTtlVerdict::Abstain;
            };
            let Some(value) = binding.value() else {
                return DebounceTtlVerdict::Abstain;
            };
            if !active.insert(binding.resolve_at) {
                return DebounceTtlVerdict::Abstain;
            }
            let out = eval_dedup_expr(evaluator, value, binding.resolve_at, active);
            active.remove(&binding.resolve_at);
            out
        }
        _ => DebounceTtlVerdict::Abstain,
    }
}

fn eval_mode(evaluator: &DebounceEvaluator<'_, '_>, expr: &Expression<'_>) -> ModeState {
    let inner = expr.get_inner_expression();
    if unbound_undefined(evaluator, inner) || matches!(inner, Expression::NullLiteral(_)) {
        return ModeState::Absent;
    }
    match literal_expr(inner, evaluator.const_strings).as_deref() {
        Some("debounce") => ModeState::Debounce,
        Some(_) => ModeState::Other,
        None => ModeState::Dynamic,
    }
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

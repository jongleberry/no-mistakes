use super::ModeState;
use crate::ts_queues::debounce::DebounceEvaluator;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_span::GetSpan;

pub(super) fn eval_mode(evaluator: &DebounceEvaluator<'_, '_>, expr: &Expression<'_>) -> ModeState {
    eval_mode_inner(evaluator, expr, expr.span().start, 0)
}

fn eval_mode_inner(
    evaluator: &DebounceEvaluator<'_, '_>,
    expr: &Expression<'_>,
    at: u32,
    depth: u8,
) -> ModeState {
    if depth > 8 {
        return ModeState::Dynamic;
    }
    let inner = expr.get_inner_expression();
    if super::unbound_undefined(evaluator, inner) || matches!(inner, Expression::NullLiteral(_)) {
        return ModeState::Absent;
    }
    match inner {
        Expression::StringLiteral(s) => {
            mode_from_str(no_mistakes_ts_facts::ast::js_literal(s).as_ref())
        }
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()
            .filter(|q| q.value.cooked.is_some())
            .map(no_mistakes_ts_facts::ast::template_quasi_text)
            .map_or(ModeState::Dynamic, |s| mode_from_str(s.as_ref())),
        Expression::Identifier(id) => match immutable_const_init(evaluator, id, at) {
            Some((init, resolve_at)) => eval_mode_inner(evaluator, init, resolve_at, depth + 1),
            None => ModeState::Dynamic,
        },
        _ => ModeState::Dynamic,
    }
}

fn mode_from_str(value: &str) -> ModeState {
    if value == "debounce" {
        ModeState::Debounce
    } else {
        ModeState::Other
    }
}

pub(super) fn immutable_const_init<'a>(
    evaluator: &DebounceEvaluator<'a, '_>,
    id: &IdentifierReference<'_>,
    at: u32,
) -> Option<(&'a Expression<'a>, u32)> {
    let mut expected_span = None;
    if let Some(scoping) = evaluator.scoping {
        let symbol = evaluator.referenced_symbol(id)?;
        if !scoping.symbol_flags(symbol).is_const_variable()
            || scoping
                .get_resolved_references(symbol)
                .any(|reference| reference.is_write())
        {
            return None;
        }
        expected_span = Some(scoping.symbol_span(symbol));
    }
    let binding = evaluator.object_bindings.lookup(id.name.as_str(), at)?;
    if expected_span.is_some_and(|span| binding.binding_span != Some(span))
        || evaluator.object_bindings.is_mutated(binding.resolve_at)
    {
        return None;
    }
    let init = binding.init?;
    (init.span().end <= id.span.start).then_some((init, binding.resolve_at))
}

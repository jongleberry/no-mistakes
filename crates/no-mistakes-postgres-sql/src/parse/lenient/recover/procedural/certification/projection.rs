use crate::{fx::FxHashSet, SqlFunctionCallFact};
use sqlparser::tokenizer::TokenWithSpan;

use super::super::{lock_values, BodyState};

/// Retain best-effort expression facts after an incomplete block walk.
pub(super) fn recover_incomplete_body(
    tokens: &[TokenWithSpan],
    calls: &mut Vec<SqlFunctionCallFact>,
) {
    let mut seen: FxHashSet<_> = calls.iter().map(|call| (call.line, call.column)).collect();
    let mut state = BodyState::default();
    let mut recovered = Vec::new();
    for chunk in super::super::super::super::chunks::located_chunks(tokens) {
        let (expressions, _) = lock_values::projected_values_checked(chunk, &mut state);
        for expression in expressions {
            crate::function_calls::collect_expression(&expression, &mut recovered, None, false);
        }
        calls.extend(
            recovered
                .drain(..)
                .filter(|call| seen.insert((call.line, call.column))),
        );
    }
}

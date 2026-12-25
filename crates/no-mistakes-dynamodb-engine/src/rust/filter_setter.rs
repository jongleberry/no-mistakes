use super::builder::eval_rust_str;
use super::builder_scalar::{eval_rust_opt, OptEval};
use crate::facts::{DynamoOperationFact, StaticValue};
use syn::Expr;

/// The rule asks only whether a filter is sent, so every value but a literal
/// `None` counts as one, also when its text cannot be read.
pub(super) fn apply_filter_setter(
    name: &str,
    value: Option<&Expr>,
    fact: &mut DynamoOperationFact,
) {
    let (present, text) = if name == "set_filter_expression" {
        match eval_rust_opt(value, eval_rust_str) {
            OptEval::Some(text) => (true, Some(text)),
            OptEval::None => (false, None),
            OptEval::Dynamic => (true, None),
        }
    } else {
        (true, value.and_then(eval_rust_str))
    };
    fact.filter_expression_present = present;
    fact.filter_expression = text.map_or(StaticValue::Unknown, StaticValue::Known);
}

//! Expressions that choose between two values.

use super::{Evaluator, Value, Values};
use oxc_syntax::operator::LogicalOperator;

impl Evaluator<'_> {
    /// Keeps each side that can be the result. The right side always counts:
    /// statements have no order here, so a variable or a field that is empty at
    /// first shows only the values that code gives it later.
    pub(super) fn logical(
        &mut self,
        operator: LogicalOperator,
        left: &Values,
        right: Values,
    ) -> Values {
        let mut values = right;
        if operator == LogicalOperator::And && left.is_empty() && self.is_open(left) {
            values.insert(Value::Falsy);
        }
        for value in left.iter() {
            let empty = matches!(value, Value::Text(text) if self.texts[text as usize].is_empty());
            let kept = match operator {
                LogicalOperator::Coalesce => value != Value::Undefined,
                LogicalOperator::Or => !empty && !matches!(value, Value::Undefined | Value::Falsy),
                LogicalOperator::And => empty || value == Value::Undefined,
            };
            if kept {
                values.insert(value);
            } else if operator == LogicalOperator::And && self.may_be_falsy(value) {
                values.insert(Value::Falsy);
            }
        }
        values
    }

    /// Whether a value other than an empty text or `undefined` can be falsy.
    /// Numbers and booleans are texts here.
    fn may_be_falsy(&self, value: Value) -> bool {
        match value {
            Value::Unknown | Value::Falsy => true,
            Value::Text(text) => matches!(&*self.texts[text as usize], "0" | "false" | "NaN"),
            _ => false,
        }
    }

    /// A parameter or a destructured name takes its default for `undefined` only.
    pub(super) fn with_default(&mut self, values: &Values, default: &Values) -> Values {
        let mut result = values.defined();
        let can_be_missing = values.contains(Value::Undefined) || values.contains(Value::Falsy);
        if can_be_missing || self.is_open(values) {
            result.extend(default);
        }
        result
    }
}

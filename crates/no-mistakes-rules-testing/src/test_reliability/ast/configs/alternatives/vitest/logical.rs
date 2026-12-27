use super::{Collector, Path, Value, Values};
use oxc_ast::ast::LogicalExpression;
use oxc_syntax::operator::LogicalOperator;

impl<'a> Collector<'_, 'a> {
    pub(super) fn logical_values(
        &self,
        logical: &'a LogicalExpression<'a>,
        path: Path<'a>,
        budget: &mut usize,
    ) -> Values<'a> {
        let mut result = Vec::new();
        for (left, mut next) in self.retry_values(&logical.left, path, budget) {
            if matches!(left, Value::Unknown | Value::Missing) {
                result.push((Value::Unknown, next.clone()));
                if logical.operator == LogicalOperator::Coalesce {
                    next.replaceable = true;
                } else if let Some(branch) = self.branch_path(
                    &next,
                    &logical.left,
                    logical.operator == LogicalOperator::And,
                ) {
                    next = branch;
                    // An opaque left value may always short-circuit.
                    next.replaceable |= !self.is_supported_runtime_condition(&logical.left, 0);
                } else {
                    continue;
                }
            } else {
                let truthy = !matches!(
                    left,
                    Value::Undefined | Value::Count(0) | Value::Boolean(false)
                );
                let use_right = match logical.operator {
                    LogicalOperator::And => truthy,
                    LogicalOperator::Or => !truthy,
                    LogicalOperator::Coalesce => matches!(left, Value::Undefined),
                };
                if !use_right {
                    result.push((left, next));
                    continue;
                }
            }
            result.extend(self.retry_values(&logical.right, next, budget));
        }
        result
    }
}

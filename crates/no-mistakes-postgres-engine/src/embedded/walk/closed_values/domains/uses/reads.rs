use super::{unwrap_ts_wrappers, Expression, Uses};
use oxc_ast::ast::{BinaryExpression, BinaryOperator};
impl Uses {
    pub(super) fn allow_binary(&mut self, expression: &BinaryExpression<'_>) {
        if matches!(
            expression.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ) {
            for operand in [&expression.left, &expression.right] {
                self.allow_guard(operand);
            }
        }
    }

    pub(super) fn allow_guard(&mut self, e: &Expression<'_>) {
        match unwrap_ts_wrappers(e) {
            Expression::StaticMemberExpression(m) if !m.optional => self.allow_field(&m.object),
            // A shadowed Boolean may be arbitrary code. Only pass it a
            // primitive column, using the same proof as a tagged interpolation.
            Expression::CallExpression(call) if call.callee.is_specific_id("Boolean") => {
                let [argument] = call.arguments.as_slice() else {
                    return;
                };
                let Some(Expression::StaticMemberExpression(field)) =
                    argument.as_expression().map(unwrap_ts_wrappers)
                else {
                    return;
                };
                if let Expression::Identifier(row) = unwrap_ts_wrappers(&field.object) {
                    self.tagged_reads
                        .insert(row.span.start, Some(field.property.name.to_string()));
                }
            }
            other => self.allow_field(other),
        }
    }
    pub(super) fn allow_field(&mut self, e: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(e) {
            self.field_reads.insert(id.span.start);
        }
    }
    pub(super) fn allow(&mut self, e: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(e) {
            self.safe.insert(id.span.start);
        }
    }
}

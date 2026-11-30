use super::{expressions, write_targets, Expression};

pub(super) fn has_dynamic_member(expression: &Expression<'_>) -> bool {
    match expressions::unwrap_value_wrappers(expression) {
        Expression::ComputedMemberExpression(member) => {
            write_targets::static_key(&member.expression).is_none()
                || has_dynamic_member(&member.object)
        }
        Expression::StaticMemberExpression(member) => has_dynamic_member(&member.object),
        Expression::ConditionalExpression(value) => {
            has_dynamic_member(&value.consequent) || has_dynamic_member(&value.alternate)
        }
        Expression::LogicalExpression(value) => {
            has_dynamic_member(&value.left) || has_dynamic_member(&value.right)
        }
        Expression::SequenceExpression(sequence) => {
            sequence.expressions.last().is_some_and(has_dynamic_member)
        }
        _ => false,
    }
}

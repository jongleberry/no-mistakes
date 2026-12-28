use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn may_be_skipped(call: &CallExpression<'_>) -> bool {
    call.optional || expression_may_skip(&call.callee)
}

fn expression_may_skip(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::ParenthesizedExpression(_) | Expression::ChainExpression(_) => false,
        Expression::CallExpression(call) => may_be_skipped(call),
        Expression::TSNonNullExpression(expr) => expression_may_skip(&expr.expression),
        _ => expression
            .as_member_expression()
            .is_some_and(|member| member.optional() || expression_may_skip(member.object())),
    }
}

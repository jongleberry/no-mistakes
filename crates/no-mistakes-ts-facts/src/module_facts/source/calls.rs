use oxc_ast::ast::{CallExpression, ChainElement, Expression};

pub(super) fn may_be_skipped(call: &CallExpression<'_>) -> bool {
    call.optional || expression_may_skip(&call.callee)
}

fn chain_element_may_skip(element: &ChainElement<'_>) -> bool {
    match element {
        ChainElement::CallExpression(call) => may_be_skipped(call),
        ChainElement::TSNonNullExpression(expr) => expression_may_skip(&expr.expression),
        _ => element
            .as_member_expression()
            .is_some_and(|member| member.optional() || expression_may_skip(member.object())),
    }
}

fn expression_may_skip(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::ParenthesizedExpression(_) => false,
        Expression::ChainExpression(chain) => chain_element_may_skip(&chain.expression),
        Expression::CallExpression(call) => may_be_skipped(call),
        Expression::TSNonNullExpression(expr) => expression_may_skip(&expr.expression),
        _ => expression
            .as_member_expression()
            .is_some_and(|member| member.optional() || expression_may_skip(member.object())),
    }
}

use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn may_be_skipped(call: &CallExpression<'_>) -> bool {
    call.optional || expression_may_skip(&call.callee)
}

fn expression_may_skip(mut expression: &Expression<'_>) -> bool {
    loop {
        match expression {
            Expression::ParenthesizedExpression(_) | Expression::ChainExpression(_) => {
                return false;
            }
            Expression::CallExpression(call) => {
                if call.optional {
                    return true;
                }
                expression = &call.callee;
            }
            Expression::TSNonNullExpression(expr) => expression = &expr.expression,
            _ => {
                let Some(member) = expression.as_member_expression() else {
                    return false;
                };
                if member.optional() {
                    return true;
                }
                expression = member.object();
            }
        }
    }
}

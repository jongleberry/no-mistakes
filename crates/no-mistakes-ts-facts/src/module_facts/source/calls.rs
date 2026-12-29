use oxc_ast::{
    ast::{CallExpression, Expression},
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;

pub(super) fn may_be_skipped(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    if call.optional || expression_may_skip(&call.callee) {
        return true;
    }

    // The receiver and callee run before the guard. Check the span first so
    // we only inspect a chain for calls inside its arguments or computed key.
    for ancestor in semantic.nodes().ancestor_kinds(call.node_id.get()) {
        match ancestor {
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => break,
            AstKind::CallExpression(outer)
                if call.span.start >= outer.callee.span().end
                    && (outer.optional || expression_may_skip(&outer.callee)) =>
            {
                return true
            }
            AstKind::ComputedMemberExpression(member)
                if call.span.start >= member.expression.span().start
                    && (member.optional || expression_may_skip(&member.object)) =>
            {
                return true
            }
            _ => {}
        }
    }
    false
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

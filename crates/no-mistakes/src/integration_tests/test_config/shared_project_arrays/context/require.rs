use oxc_ast::ast::{Argument, Expression};

fn is_direct_literal_require(expression: &Expression<'_>) -> bool {
    matches!(
        crate::codebase::ts_source::unwrap_ts_wrappers(expression),
        Expression::CallExpression(call)
            if matches!(&call.callee, Expression::Identifier(id) if id.name == "require")
                && matches!(call.arguments.as_slice(), [Argument::StringLiteral(_)])
    )
}

pub(super) fn is_literal_require_expr(expression: &Expression<'_>) -> bool {
    match crate::codebase::ts_source::unwrap_ts_wrappers(expression) {
        Expression::StaticMemberExpression(member) => is_direct_literal_require(&member.object),
        other => is_direct_literal_require(other),
    }
}

pub(super) fn is_nested_literal_require_expr(expression: &Expression<'_>) -> bool {
    match crate::codebase::ts_source::unwrap_ts_wrappers(expression) {
        Expression::StaticMemberExpression(member) => {
            !is_direct_literal_require(&member.object)
                && is_any_literal_require_expr(&member.object)
        }
        _ => false,
    }
}

pub(super) fn is_any_literal_require_expr(expression: &Expression<'_>) -> bool {
    match crate::codebase::ts_source::unwrap_ts_wrappers(expression) {
        Expression::StaticMemberExpression(member) => is_any_literal_require_expr(&member.object),
        other => is_direct_literal_require(other),
    }
}

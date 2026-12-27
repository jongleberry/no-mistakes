use crate::server_routes_extract::model::HonoExport;
use oxc_ast::ast::{ArrowFunctionBody, Expression, Function, FunctionBody, Statement};

impl HonoExport {
    pub(in crate::server_routes_extract::extract) fn from_function(
        function: &Function<'_>,
    ) -> Self {
        if returns_string(function) {
            Self::PathBuilder
        } else {
            Self::Handler
        }
    }
}

pub(in crate::server_routes_extract::extract) fn returns_string(function: &Function<'_>) -> bool {
    !function.r#async && !function.generator && function.body.as_deref().is_some_and(string_body)
}

pub(in crate::server_routes_extract::extract) fn string_factory(expr: &Expression<'_>) -> bool {
    match expr.get_inner_expression() {
        Expression::FunctionExpression(function) => returns_string(function),
        Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => string_body(body),
            body => string_result(body.to_expression()),
        },
        _ => false,
    }
}

// A single unconditional return is enough to rule out middleware. A
// conditional return or another call leaves the result uncertain.
fn string_body(body: &FunctionBody<'_>) -> bool {
    matches!(body.statements.as_slice(), [Statement::ReturnStatement(ret)]
        if ret.argument.as_ref().is_some_and(string_result))
}

fn string_result(expr: &Expression<'_>) -> bool {
    matches!(
        expr.get_inner_expression(),
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
    )
}

use super::super::helpers::const_string;
use crate::server_routes_extract::model::HonoExport;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, Function, FunctionBody, Statement,
};

impl HonoExport {
    pub(in crate::server_routes_extract::extract) fn from_function(
        function: &Function<'_>,
    ) -> Self {
        if function.r#async || function.generator {
            return Self::Handler;
        }
        function
            .body
            .as_deref()
            .map_or(Self::Handler, Self::from_body)
    }

    pub(in crate::server_routes_extract::extract) fn from_arrow(
        arrow: &ArrowFunctionExpression<'_>,
    ) -> Self {
        if arrow.r#async {
            return Self::Handler;
        }
        match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => Self::from_body(body),
            body => Self::from_result(body.to_expression()),
        }
    }

    // Only a single unconditional return rules out middleware.
    fn from_body(body: &FunctionBody<'_>) -> Self {
        let [Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
            return Self::Handler;
        };
        ret.argument
            .as_ref()
            .map_or(Self::Handler, Self::from_result)
    }

    fn from_result(expr: &Expression<'_>) -> Self {
        match expr.get_inner_expression() {
            value @ (Expression::StringLiteral(_) | Expression::TemplateLiteral(_)) => {
                Self::PathBuilder(const_string(value))
            }
            _ => Self::Handler,
        }
    }
}

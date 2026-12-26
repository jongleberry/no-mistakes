use super::{CallExpression, Expression, LowerError, Syntax, Value};

impl Syntax<'_, '_> {
    // A synchronous factory whose only operation is returning a binding
    // preserves the binding itself, including any deferred callback effects.
    pub(super) fn returned_binding(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<Result<Value, LowerError>> {
        use oxc_ast::ast::{ArrowFunctionBody, Statement};
        if !call.arguments.is_empty() {
            return None;
        }
        let body = match call.callee.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow)
                if !arrow.r#async
                    && arrow.params.items.is_empty()
                    && arrow.params.rest.is_none() =>
            {
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(block) => block,
                    other => return self.returned_identifier(other.as_expression()?),
                }
            }
            Expression::FunctionExpression(func)
                if !func.r#async
                    && !func.generator
                    && func.params.items.is_empty()
                    && func.params.rest.is_none() =>
            {
                func.body.as_ref()?
            }
            _ => return None,
        };
        let [Statement::ReturnStatement(stmt)] = body.statements.as_slice() else {
            return None;
        };
        self.returned_identifier(stmt.argument.as_ref()?)
    }

    fn returned_identifier(&self, expr: &Expression<'_>) -> Option<Result<Value, LowerError>> {
        matches!(expr.get_inner_expression(), Expression::Identifier(_)).then(|| self.value(expr))
    }
}

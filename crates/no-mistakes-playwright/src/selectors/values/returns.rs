use super::{distinct, Access, Resolver};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Class, Expression, Function, ReturnStatement,
    Statement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

impl<'a> Resolver<'_, 'a> {
    /// The strings a called function expression can return.
    pub(super) fn function(&mut self, expression: &Expression<'a>) -> Vec<String> {
        match expression {
            Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => {
                if let Some(body) = arrow.body.as_expression() {
                    return self.expression(body, &Access::Value);
                }
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => self.returned(&body.statements),
                    _ => Vec::new(),
                }
            }
            Expression::FunctionExpression(function) => self.returns(function),
            _ => Vec::new(),
        }
    }

    pub(super) fn returns(&mut self, function: &Function<'a>) -> Vec<String> {
        if function.r#async || function.generator {
            return Vec::new();
        }
        function
            .body
            .as_ref()
            .map_or_else(Vec::new, |body| self.returned(&body.statements))
    }

    fn returned(&mut self, statements: &[Statement<'a>]) -> Vec<String> {
        let mut returns = Returns {
            resolver: self,
            values: Vec::new(),
        };
        for statement in statements {
            returns.visit_statement(statement);
        }
        // Several returns of a call graph repeat the same strings.
        distinct(&mut returns.values);
        returns.values
    }
}

struct Returns<'v, 'r, 'a> {
    resolver: &'v mut Resolver<'r, 'a>,
    values: Vec<String>,
}

impl<'a> Visit<'a> for Returns<'_, '_, 'a> {
    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        if let Some(argument) = &statement.argument {
            let values = self.resolver.expression(argument, &Access::Value);
            self.values.extend(values);
        }
    }

    // A nested function returns to its own caller.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
}

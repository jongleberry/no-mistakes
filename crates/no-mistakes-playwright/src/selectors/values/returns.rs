use super::origin::{distinct, require_imports};
use super::{Access, Resolver, StaticValue};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Class, Expression, FormalParameters, Function,
    ReturnStatement, Statement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

impl<'a> Resolver<'_, 'a> {
    /// The strings a called function expression can return.
    pub(super) fn function(&mut self, expression: &Expression<'a>) -> Vec<StaticValue> {
        match expression {
            Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => {
                if let Some(body) = arrow.body.as_expression() {
                    return self.called(&arrow.params, |resolver| {
                        resolver.expression(body, &Access::Value)
                    });
                }
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => self
                        .called(&arrow.params, |resolver| {
                            resolver.returned(&body.statements)
                        }),
                    _ => self.unread(),
                }
            }
            Expression::FunctionExpression(function) => self.returns(function),
            _ => self.unread(),
        }
    }

    pub(super) fn returns(&mut self, function: &Function<'a>) -> Vec<StaticValue> {
        match &function.body {
            Some(body) if !function.r#async && !function.generator => self
                .called(&function.params, |resolver| {
                    resolver.returned(&body.statements)
                }),
            _ => self.unread(),
        }
    }

    /// What a function returns for one call may depend on its parameters, so
    /// one unreadable result leaves every call unknown. Without parameters the
    /// readable results stay.
    fn called(
        &mut self,
        params: &FormalParameters<'a>,
        body: impl FnOnce(&mut Self) -> Vec<StaticValue>,
    ) -> Vec<StaticValue> {
        let outer = std::mem::take(&mut self.gap);
        let mut values = body(self);
        let parameterized = !params.items.is_empty() || params.rest.is_some();
        let unknown = parameterized && self.gap;
        self.gap |= outer;
        if unknown {
            return Vec::new();
        }
        if parameterized {
            require_imports(&mut values);
        }
        values
    }

    /// Reaching the end returns `undefined`, which is no string.
    fn returned(&mut self, statements: &[Statement<'a>]) -> Vec<StaticValue> {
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
    values: Vec<StaticValue>,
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

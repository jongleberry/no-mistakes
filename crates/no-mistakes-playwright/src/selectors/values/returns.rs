use super::expression::unwrap;
use super::origin::{at_most, distinct, require_imports};
use super::{Access, Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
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
                        (resolver.expression(body, &Access::Value), is_plain(body))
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

    /// What a function returns for one call may depend on its parameters, so a
    /// call is sure to give a string only when that is all the body can return.
    /// Without parameters the results are like the branches of a ternary.
    fn called(
        &mut self,
        params: &FormalParameters<'a>,
        body: impl FnOnce(&mut Self) -> (Vec<StaticValue>, bool),
    ) -> Vec<StaticValue> {
        let outer = std::mem::take(&mut self.gap);
        let (mut values, plain) = body(self);
        if !params.items.is_empty() || params.rest.is_some() {
            let certainty = match self.gap {
                true => Certainty::Partial,
                false if plain && values.len() == 1 => Certainty::Sure,
                false => Certainty::OneOf,
            };
            at_most(&mut values, certainty);
            require_imports(&mut values);
        }
        self.gap |= outer;
        values
    }

    /// The strings, and whether each call that returns gives the only one.
    /// Reaching the end returns `undefined`, which is no string.
    fn returned(&mut self, statements: &[Statement<'a>]) -> (Vec<StaticValue>, bool) {
        let mut returns = Returns {
            resolver: self,
            values: Vec::new(),
            count: 0,
        };
        for statement in statements {
            returns.visit_statement(statement);
        }
        // Several returns of a call graph repeat the same strings.
        distinct(&mut returns.values);
        let last = match statements.last() {
            Some(Statement::ReturnStatement(last)) => last.argument.as_ref(),
            _ => None,
        };
        let plain = returns.count == 1 && last.is_some_and(is_plain);
        (returns.values, plain)
    }
}

/// Whether nothing in the expression chooses between a string and no string.
fn is_plain(expression: &Expression<'_>) -> bool {
    matches!(
        unwrap(expression),
        Expression::StringLiteral(_)
            | Expression::StaticMemberExpression(_)
            | Expression::CallExpression(_)
    )
}

struct Returns<'v, 'r, 'a> {
    resolver: &'v mut Resolver<'r, 'a>,
    values: Vec<StaticValue>,
    count: usize,
}

impl<'a> Visit<'a> for Returns<'_, '_, 'a> {
    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        self.count += 1;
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

use super::{LowerError, Syntax, Trial, Value};
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

impl Syntax<'_, '_> {
    pub(super) fn logged_call(
        &self,
        call: &oxc_ast::ast::CallExpression<'_>,
        method: &str,
    ) -> Result<Value, LowerError> {
        let args = self.logged_arguments(call)?;
        Ok(Value::ConsoleLog(method.into(), args))
    }

    fn logged_arguments(
        &self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Result<Vec<Value>, LowerError> {
        let mut args = self.lower_arguments(&call.arguments, Self::logged_value)?;
        if let Some(facts) = crate::test_flow::containers::implicit::formatted(self, call) {
            args.push(Value::Container(Box::new(facts)));
        }
        Ok(args)
    }

    /// A log discards its arguments, so it needs the values in evaluation order
    /// without the plain-value restriction used for binding helper parameters.
    pub(super) fn logged_value(&self, expr: &Expression<'_>) -> Result<Value, LowerError> {
        self.log_operand(expr, true)
    }

    pub(super) fn evaluated_operand(&self, expr: &Expression<'_>) -> Result<Value, LowerError> {
        self.log_operand(expr, false)
    }

    fn logged_fallback(&self, expr: &Expression<'_>) -> Result<Value, LowerError> {
        // The result is discarded. Keep operation checks and inspect calls
        // whose callbacks can use their own parameters without capturing a page.
        let mut facts = crate::test_flow::containers::collect(self, expr, Trial::Absent);
        let mut calls = LoggedCalls {
            syntax: self,
            values: Vec::new(),
        };
        calls.visit_expression(expr);
        facts.elements = Some(calls.values.into_iter().collect::<Result<_, _>>()?);
        Ok(Value::Container(Box::new(facts)))
    }

    fn log_operand(&self, expr: &Expression<'_>, discarded: bool) -> Result<Value, LowerError> {
        let mut elements = Vec::new();
        let mut facts;
        match expr.get_inner_expression() {
            // Only the logger discards these values. A nested call can run them.
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                if discarded =>
            {
                return Ok(Value::Other)
            }
            Expression::NewExpression(new) => {
                let callee = self.evaluated_operand(&new.callee)?;
                let args = self.lower_arguments(&new.arguments, Self::evaluated_operand)?;
                return Ok(Value::New(Box::new(callee), args));
            }
            Expression::BinaryExpression(_)
            | Expression::LogicalExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::UnaryExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ChainExpression(_) => return self.logged_fallback(expr),
            Expression::ArrayExpression(array) => {
                // Array spreads iterate their input before the logger sees it.
                facts = crate::test_flow::containers::collect(self, expr, Trial::Absent);
                for item in &array.elements {
                    if let ArrayExpressionElement::SpreadElement(spread) = item {
                        elements.push(self.log_operand(&spread.argument, discarded)?);
                    } else if let Some(value) = item.as_expression() {
                        elements.push(self.log_operand(value, discarded)?);
                    }
                }
            }
            Expression::ObjectExpression(object) => {
                // Computed keys can coerce objects and spreads can run getters.
                facts = crate::test_flow::containers::collect(self, expr, Trial::Absent);
                for item in &object.properties {
                    let (key, value) = match item {
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            (None, Some(&spread.argument))
                        }
                        ObjectPropertyKind::ObjectProperty(property) => {
                            (property.key.as_expression(), Some(&property.value))
                        }
                        ObjectPropertyKind::MethodProperty(method) => {
                            (method.key.as_expression(), None)
                        }
                    };
                    for expression in key.into_iter().chain(value) {
                        elements.push(self.log_operand(expression, discarded)?);
                    }
                }
            }
            _ => {
                return self.value(expr).or_else(|_| self.logged_fallback(expr));
            }
        }
        facts.elements = Some(elements);
        Ok(Value::Container(Box::new(facts)))
    }
}

struct LoggedCalls<'a, 'b, 'ast> {
    syntax: &'a Syntax<'b, 'ast>,
    values: Vec<Result<Value, LowerError>>,
}

impl<'ast> Visit<'ast> for LoggedCalls<'_, '_, 'ast> {
    // Storing a function in a logged expression does not execute its body.
    fn visit_function(&mut self, _: &oxc_ast::ast::Function<'ast>, _: oxc_semantic::ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'ast>) {
    }

    fn visit_property_definition(&mut self, field: &oxc_ast::ast::PropertyDefinition<'ast>) {
        self.visit_property_key(&field.key);
        if field.r#static {
            if let Some(value) = &field.value {
                self.visit_expression(value);
            }
        }
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'ast>) {
        self.values
            .push(self.syntax.lower_call(call, false).or_else(|_| {
                // One opaque argument must not hide a callback in another argument.
                let callee = self.syntax.evaluated_operand(&call.callee)?;
                let args = self
                    .syntax
                    .lower_arguments(&call.arguments, Syntax::evaluated_operand)?;
                Ok(Value::Call(Box::new(callee), args, false))
            }));
    }

    fn visit_new_expression(&mut self, new: &oxc_ast::ast::NewExpression<'ast>) {
        self.values.push(
            self.syntax
                .evaluated_operand(&new.callee)
                .and_then(|callee| {
                    let args = self
                        .syntax
                        .lower_arguments(&new.arguments, Syntax::evaluated_operand)?;
                    Ok(Value::New(Box::new(callee), args))
                }),
        );
    }
}

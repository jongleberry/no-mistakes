use super::{LowerError, Syntax, Trial, Value};
use crate::test_flow::ContainerFacts;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

impl Syntax<'_, '_> {
    /// A log discards its arguments, so it needs the values in evaluation order
    /// without the plain-value restriction used for binding helper parameters.
    pub(super) fn logged_value(&self, expr: &Expression<'_>) -> Result<Value, LowerError> {
        let mut elements = Vec::new();
        let mut facts = ContainerFacts::default();
        match expr.get_inner_expression() {
            Expression::ArrayExpression(array) => {
                for item in &array.elements {
                    if let ArrayExpressionElement::SpreadElement(spread) = item {
                        elements.push(self.logged_value(&spread.argument)?);
                    } else if let Some(value) = item.as_expression() {
                        elements.push(self.logged_value(value)?);
                    }
                }
            }
            Expression::ObjectExpression(object) => {
                if object
                    .properties
                    .iter()
                    .any(|item| matches!(item, ObjectPropertyKind::SpreadProperty(_)))
                {
                    facts = crate::test_flow::containers::collect(self, expr, Trial::Absent);
                }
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
                        elements.push(self.logged_value(expression)?);
                    }
                }
            }
            _ => {
                return self.value(expr).or_else(|_| {
                    // The result is discarded. Keep operation checks and inspect calls
                    // whose callbacks can use their own parameters without capturing a page.
                    let mut facts =
                        crate::test_flow::containers::collect(self, expr, Trial::Absent);
                    let mut calls = LoggedCalls {
                        syntax: self,
                        values: Vec::new(),
                    };
                    calls.visit_expression(expr);
                    facts.elements = Some(calls.values.into_iter().collect::<Result<_, _>>()?);
                    Ok(Value::Container(Box::new(facts)))
                });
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
                let callee = self.syntax.logged_value(&call.callee)?;
                let args = self
                    .syntax
                    .lower_arguments(&call.arguments, Syntax::logged_value)?;
                Ok(Value::Call(Box::new(callee), args, false))
            }));
    }

    fn visit_new_expression(&mut self, new: &oxc_ast::ast::NewExpression<'ast>) {
        self.values
            .push(self.syntax.logged_value(&new.callee).and_then(|callee| {
                let args = self
                    .syntax
                    .lower_arguments(&new.arguments, Syntax::logged_value)?;
                Ok(Value::New(Box::new(callee), args))
            }));
    }
}

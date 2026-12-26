use super::{LowerError, Syntax, Value};
use crate::test_flow::ContainerFacts;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};

impl Syntax<'_, '_> {
    /// A log discards its arguments, so it needs the values in evaluation order
    /// without the plain-value restriction used for binding helper parameters.
    pub(super) fn logged_value(&self, expr: &Expression<'_>) -> Result<Value, LowerError> {
        let mut elements = Vec::new();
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
            _ => return self.value(expr),
        }
        Ok(Value::Container(Box::new(ContainerFacts {
            elements: Some(elements),
            ..Default::default()
        })))
    }
}

use super::Syntax;
use crate::test_flow::{containers, ContainerReferences, TemplatePart, Trial, Value};
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, ForStatementInit, ObjectExpression,
    ObjectPropertyKind, PropertyKey, TemplateLiteral, UnaryOperator,
};

impl Syntax<'_, '_> {
    /// The properties of an object literal, if each value is plain enough to
    /// hand to a helper or destructure.
    pub(super) fn record(
        &self,
        object: &ObjectExpression<'_>,
    ) -> Option<Vec<(std::sync::Arc<str>, Value)>> {
        object
            .properties
            .iter()
            .map(|property| {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return None;
                };
                let value = property.value.get_inner_expression();
                if !is_plain(value) {
                    return None;
                }
                let key = property.key.static_name()?;
                Some((key.as_str()?.into(), self.value(value).ok()?))
            })
            .collect()
    }

    /// The elements of an array literal, if each item is plain enough to
    /// destructure or pass through.
    pub(super) fn array_elements(&self, array: &ArrayExpression<'_>) -> Option<Vec<Value>> {
        array
            .elements
            .iter()
            .map(|element| match element {
                ArrayExpressionElement::Elision(_) => Some(Value::Other),
                ArrayExpressionElement::SpreadElement(_) => None,
                _ => {
                    let value = element.as_expression()?.get_inner_expression();
                    if !is_plain(value) {
                        return None;
                    }
                    self.value(value).ok()
                }
            })
            .collect()
    }

    pub(super) fn trial(&self, object: &ObjectExpression<'_>) -> Trial {
        object
            .properties
            .iter()
            .rev()
            .find_map(|property| {
                let value = match property {
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        match spread.argument.get_inner_expression() {
                            Expression::ObjectExpression(object) => self.trial(object),
                            _ => Trial::Unknown,
                        }
                    }
                    ObjectPropertyKind::ObjectProperty(property)
                        if property.key.as_expression().is_some() =>
                    {
                        Trial::Unknown
                    }
                    ObjectPropertyKind::ObjectProperty(property)
                        if static_key(&property.key, "trial") =>
                    {
                        match property.value.get_inner_expression() {
                            Expression::BooleanLiteral(value) => Trial::Literal(value.value),
                            Expression::Identifier(id) => {
                                self.symbol(id).map_or(Trial::Unknown, Trial::Binding)
                            }
                            _ => Trial::Unknown,
                        }
                    }
                    _ => Trial::Absent,
                };
                (!matches!(value, Trial::Absent)).then_some(value)
            })
            .unwrap_or_default()
    }

    pub(super) fn for_header(
        &self,
        init: Option<&ForStatementInit<'_>>,
        test: Option<&Expression<'_>>,
        update: Option<&Expression<'_>>,
    ) -> ContainerReferences {
        let mut refs = ContainerReferences::default();
        if let Some(ForStatementInit::VariableDeclaration(decl)) = init {
            for expr in decl
                .declarations
                .iter()
                .filter_map(|item| item.init.as_ref())
            {
                refs.extend(containers::collect(self, expr, Trial::Absent).references);
            }
        } else if let Some(expr) = init.and_then(ForStatementInit::as_expression) {
            refs.extend(containers::collect(self, expr, Trial::Absent).references);
        }
        for expr in [test, update].into_iter().flatten() {
            refs.extend(containers::collect(self, expr, Trial::Absent).references);
        }
        refs
    }

    pub(super) fn template_parts(&self, template: &TemplateLiteral<'_>) -> Vec<TemplatePart> {
        let mut parts = Vec::with_capacity(template.quasis.len() + template.expressions.len());
        for (index, quasi) in template.quasis.iter().enumerate() {
            let text = quasi
                .value
                .cooked
                .and_then(|s| s.as_str())
                .unwrap_or(quasi.value.raw.as_str());
            if !text.is_empty() {
                parts.push(TemplatePart::Text(text.into()));
            }
            if let Some(expr) = template.expressions.get(index) {
                let binding = match expr.get_inner_expression() {
                    Expression::Identifier(id) => self.symbol(id),
                    _ => None,
                };
                parts.push(TemplatePart::Substitution(binding));
            }
        }
        parts
    }
}

pub(in crate::test_flow) fn static_key(key: &PropertyKey<'_>, expected: &str) -> bool {
    matches!(
        key,
        PropertyKey::StaticIdentifier(_) | PropertyKey::StaticStringLiteral(_)
    ) && key.static_name().is_some_and(|name| name == expected)
}

pub(super) fn literal(expression: &Expression<'_>) -> Option<Value> {
    Some(match expression {
        Expression::BooleanLiteral(value) => Value::Boolean(value.value),
        Expression::StringLiteral(literal) => Value::Text(literal.value.as_str()?.into()),
        Expression::NumericLiteral(number) => Value::Number(number.value),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            let Expression::NumericLiteral(number) = unary.argument.get_inner_expression() else {
                return None;
            };
            Value::Number(-number.value)
        }
        Expression::NullLiteral(_) | Expression::RegExpLiteral(_) => Value::Other,
        _ => return None,
    })
}

pub(super) fn is_plain_literal_array(expression: &Expression<'_>) -> bool {
    let Expression::ArrayExpression(array) = expression.get_inner_expression() else {
        return false;
    };
    array.elements.iter().all(|element| {
        element
            .as_expression()
            .map(Expression::get_inner_expression)
            .is_some_and(|expr| literal(expr).is_some() || expr.is_no_substitution_template())
    })
}

fn is_plain(value: &Expression<'_>) -> bool {
    matches!(
        value,
        Expression::Identifier(_) | Expression::TemplateLiteral(_)
    ) || value.is_literal()
}

use super::Syntax;
use crate::test_flow::Value;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

impl Syntax<'_, '_> {
    /// The properties of an object literal, if each value is plain enough to
    /// hand to a helper.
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
                if !matches!(
                    value,
                    Expression::Identifier(_) | Expression::TemplateLiteral(_)
                ) && !value.is_literal()
                {
                    return None;
                }
                let key = property.key.static_name()?;
                Some((key.as_str()?.into(), self.value(value)?))
            })
            .collect()
    }
}

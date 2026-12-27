use crate::fx::FxHashSet;
use oxc_ast::ast::Expression;

#[derive(PartialEq)]
pub(super) enum Row {
    Positional(usize),
    Object(FxHashSet<String>),
}

fn scalar(value: &Expression<'_>) -> bool {
    matches!(
        value.get_inner_expression(),
        Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
    )
}

fn row(value: &Expression<'_>) -> Option<Row> {
    match value.get_inner_expression() {
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .all(|item| item.as_expression().is_some_and(scalar))
            .then_some(Row::Positional(array.elements.len())),
        Expression::ObjectExpression(object) => {
            let mut fields = FxHashSet::default();
            for entry in &object.properties {
                let property = entry.as_property()?;
                let name = crate::syntax_helpers::static_property_key_name(&property.key)?;
                if property.key.is_computed() || name == "__proto__" || !scalar(&property.value) {
                    return None;
                }
                fields.insert(name.into_owned());
            }
            Some(Row::Object(fields))
        }
        value => scalar(value).then_some(Row::Positional(1)),
    }
}

pub(super) fn literal(value: &Expression<'_>) -> Option<Row> {
    let Expression::ArrayExpression(array) = value.get_inner_expression() else {
        return None;
    };
    let (first, rest) = array.elements.split_first()?;
    let shape = row(first.as_expression()?)?;
    for item in rest {
        if row(item.as_expression()?)? != shape {
            return None;
        }
    }
    Some(shape)
}

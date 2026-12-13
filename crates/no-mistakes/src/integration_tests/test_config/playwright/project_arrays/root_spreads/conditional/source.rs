use super::{shared, unwrap_ts_wrappers, ExprMap, Expression, ObjectPropertyKind};
use oxc_ast::ast::ArrayExpressionElement;
use std::collections::BTreeSet;

// Resolve only data properties. Accessors and unknown keys can run user code,
// and a spread before an array index can change which element it selects.
pub(super) fn source<'a>(
    value: &'a Expression<'a>,
    bindings: &ExprMap<'a>,
) -> Option<&'a Expression<'a>> {
    let mut seen = BTreeSet::new();
    let mut keys = Vec::new();
    let mut current = value;
    loop {
        let value = unwrap_ts_wrappers(current);
        current = match value {
            Expression::Identifier(id) => {
                if !seen.insert(id.name.as_str()) {
                    return None;
                }
                bindings.get(id.name.as_str())?
            }
            Expression::StaticMemberExpression(member) => {
                keys.push(member.property.name.to_string());
                &member.object
            }
            Expression::ComputedMemberExpression(member) => {
                keys.push(match unwrap_ts_wrappers(&member.expression) {
                    Expression::StringLiteral(key) => key.value.as_str()?.to_owned(),
                    Expression::NumericLiteral(key) => key.value.to_string(),
                    _ => return None,
                });
                &member.object
            }
            _ => {
                let Some(key) = keys.pop() else {
                    return Some(value);
                };
                property(value, &key)?
            }
        };
    }
}

fn property<'a>(value: &'a Expression<'a>, key: &str) -> Option<&'a Expression<'a>> {
    match value {
        Expression::ArrayExpression(array) => {
            let index = key.parse::<usize>().ok()?;
            let item = array.elements.get(index)?.as_expression()?;
            if index.to_string() != key
                || array.elements[..index]
                    .iter()
                    .any(|element| matches!(element, ArrayExpressionElement::SpreadElement(_)))
            {
                return None;
            }
            Some(item)
        }
        Expression::ObjectExpression(object) => {
            for field in object.properties.iter().rev() {
                let ObjectPropertyKind::ObjectProperty(data) = field else {
                    return None;
                };
                if data.key.is_computed() {
                    return None;
                }
                if shared::property_key_name(&data.key)? == key {
                    return Some(&data.value);
                }
            }
            None
        }
        _ => None,
    }
}

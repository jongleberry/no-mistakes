use super::ExprMap;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};
use std::collections::BTreeSet;

// Resolve only static data properties. Accessors and unknown keys can execute
// user code, and a spread before an array index shifts which element it reads.
pub(super) fn resolve_source<'a>(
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

use super::{shared, unwrap_ts_wrappers, ExprMap, Expression, ObjectPropertyKind};
use oxc_ast::ast::ArrayExpressionElement;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) struct Scope<'s, 'a> {
    pub(super) local: &'s ExprMap<'a>,
    pub(super) outer: &'s ExprMap<'a>,
}

pub(super) fn safe_read(value: &Expression<'_>, scope: Scope<'_, '_>) -> bool {
    let (object, key) = match value {
        Expression::StaticMemberExpression(member) => {
            (&member.object, member.property.name.to_string())
        }
        Expression::ComputedMemberExpression(member) => {
            let Some(key) = literal_key(&member.expression) else {
                return false;
            };
            (&member.object, key)
        }
        _ => return true,
    };
    // Reading a stored value does not evaluate its initializer again.
    let Some(receiver) = source(object, scope) else {
        return false;
    };
    (key == "length" && matches!(receiver, Expression::ArrayExpression(_)))
        || property(receiver, &key).is_some()
}

fn literal_key(value: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(key) => Some(key.value.as_str()?.to_owned()),
        Expression::NumericLiteral(key) => Some(key.value.to_string()),
        _ => None,
    }
}

// Resolve only data properties. Accessors and unknown keys can run user code,
// and a spread before an array index can change which element it selects.
pub(super) fn source<'a>(
    value: &'a Expression<'a>,
    scope: Scope<'_, 'a>,
) -> Option<&'a Expression<'a>> {
    let mut local = true;
    let mut seen = BTreeSet::new();
    let mut keys = Vec::new();
    let mut current = value;
    loop {
        let value = unwrap_ts_wrappers(current);
        current = match value {
            Expression::Identifier(id) => {
                // A module initializer cannot capture a factory local.
                let name = id.name.as_str();
                local &= scope.local.contains_key(name);
                if !seen.insert((local, name)) {
                    return None;
                }
                if local {
                    scope.local.get(name)?
                } else {
                    scope.outer.get(name)?
                }
            }
            Expression::StaticMemberExpression(member) => {
                keys.push(member.property.name.to_string());
                &member.object
            }
            Expression::ComputedMemberExpression(member) => {
                keys.push(literal_key(&member.expression)?);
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
                if let ObjectPropertyKind::MethodProperty(method) = field {
                    if method.key.is_computed() || shared::property_key_name(&method.key)? == key {
                        return None;
                    }
                    continue;
                }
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

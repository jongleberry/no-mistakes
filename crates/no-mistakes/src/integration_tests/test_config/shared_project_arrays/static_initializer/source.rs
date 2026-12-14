use super::ExprMap;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectMethodKind, ObjectPropertyKind};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(in crate::integration_tests::test_config) struct Scope<'s, 'a> {
    pub(in crate::integration_tests::test_config) local: &'s ExprMap<'a>,
    pub(in crate::integration_tests::test_config) outer: &'s ExprMap<'a>,
}

pub(in crate::integration_tests::test_config) fn literal_key(
    value: &Expression<'_>,
) -> Option<String> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(key) => Some(key.value.as_str()?.to_owned()),
        Expression::NumericLiteral(key) => Some(key.value.to_string()),
        _ => None,
    }
}

// Resolve only static data properties. Accessors and unknown keys can execute
// user code, and a spread before an array index shifts which element it reads.
pub(in crate::integration_tests::test_config) fn resolve_source<'a>(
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
                static_data_property(value, &key)?
            }
        };
    }
}

pub(in crate::integration_tests::test_config) fn safe_read(
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
) -> bool {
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
    let Some(receiver) = resolve_source(object, scope) else {
        return false;
    };
    match receiver {
        Expression::ArrayExpression(_) if key == "length" => true,
        Expression::ObjectExpression(object) => object_member(object, &key).is_some(),
        _ => static_data_property(receiver, &key).is_some(),
    }
}

enum ObjectMember<'a> {
    Data(&'a Expression<'a>),
    Method,
}

fn object_member<'a>(
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    key: &str,
) -> Option<ObjectMember<'a>> {
    for field in object.properties.iter().rev() {
        match field {
            ObjectPropertyKind::MethodProperty(method) => {
                if method.key.is_computed() {
                    return None;
                }
                if shared::property_key_name(&method.key)? == key {
                    return (method.kind == ObjectMethodKind::Method)
                        .then_some(ObjectMember::Method);
                }
            }
            ObjectPropertyKind::ObjectProperty(data) => {
                if data.key.is_computed() {
                    return None;
                }
                if shared::property_key_name(&data.key)? == key {
                    return Some(ObjectMember::Data(&data.value));
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => return None,
        }
    }
    None
}

pub(in crate::integration_tests::test_config) fn spread_has_getter(
    value: &Expression<'_>,
    bindings: &ExprMap<'_>,
) -> bool {
    let empty = ExprMap::new();
    let scope = Scope {
        local: &empty,
        outer: bindings,
    };
    object_has_getter(value, scope, &mut BTreeSet::new())
}

fn object_has_getter(
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    let Some(Expression::ObjectExpression(object)) = resolve_source(value, scope) else {
        return false;
    };
    let address = std::ptr::from_ref(object.as_ref()) as usize;
    if !seen.insert(address) {
        return false;
    }
    let result = object.properties.iter().any(|property| match property {
        ObjectPropertyKind::MethodProperty(method) => method.kind == ObjectMethodKind::Get,
        ObjectPropertyKind::SpreadProperty(spread) => {
            object_has_getter(&spread.argument, scope, seen)
        }
        ObjectPropertyKind::ObjectProperty(_) => false,
    });
    seen.remove(&address);
    result
}

pub(in crate::integration_tests::test_config) fn static_data_property<'a>(
    value: &'a Expression<'a>,
    key: &str,
) -> Option<&'a Expression<'a>> {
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
        Expression::ObjectExpression(object) => match object_member(object, key) {
            Some(ObjectMember::Data(value)) => Some(value),
            _ => None,
        },
        _ => None,
    }
}

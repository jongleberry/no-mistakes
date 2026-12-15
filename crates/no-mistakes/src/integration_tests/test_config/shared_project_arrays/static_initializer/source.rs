use super::scope::{is_process_env_prop, literal_key, Scope};
use super::ExprMap;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectMethodKind, ObjectPropertyKind};
use std::collections::BTreeSet;

// Resolve only static data properties. Accessors and unknown keys can execute
// user code, and a spread before an array index shifts which element it reads.
pub(in crate::integration_tests::test_config) fn resolve_source<'a>(
    value: &'a Expression<'a>,
    scope: Scope<'_, 'a>,
) -> Option<&'a Expression<'a>> {
    resolve_source_in_scope(value, scope).map(|(resolved, _)| resolved)
}

pub(in crate::integration_tests::test_config) fn resolve_source_in_scope<'a>(
    value: &'a Expression<'a>,
    scope: Scope<'_, 'a>,
) -> Option<(&'a Expression<'a>, bool)> {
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
                if local && scope.is_locally_shadowed(name) {
                    return None;
                }
                local &= scope.local.contains_key(name);
                if !seen.insert((local, name)) {
                    return None;
                }
                if local {
                    scope.local.get(name)?
                } else if scope.is_outer_reassigned(name) {
                    return None;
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
                    return Some((value, local));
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
    if is_process_env_prop(value, scope) {
        return true;
    }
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
    let scope = Scope::new(&empty, bindings);
    object_has_getter(value, scope, &mut BTreeSet::new())
}

pub(in crate::integration_tests::test_config) fn object_expr_has_getter(
    object: &oxc_ast::ast::ObjectExpression<'_>,
    bindings: &ExprMap<'_>,
) -> bool {
    let empty = ExprMap::new();
    let scope = Scope::new(&empty, bindings);
    object_properties_have_getter(object, scope, &mut BTreeSet::new())
}

fn object_has_getter(
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    let Some(Expression::ObjectExpression(object)) = resolve_source(value, scope) else {
        return false;
    };
    object_properties_have_getter(object, scope, seen)
}

fn object_properties_have_getter(
    object: &oxc_ast::ast::ObjectExpression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    let address = std::ptr::from_ref(object) as usize;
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

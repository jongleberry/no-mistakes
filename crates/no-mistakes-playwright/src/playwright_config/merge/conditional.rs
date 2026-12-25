use super::DeviceNames;
use crate::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, PropertyKey, UnaryOperator,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn omitted_spread_starts<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    devices: &DeviceNames,
) -> BTreeSet<u32> {
    let mut missing = BTreeSet::new();
    let mut stack = vec![object];
    let mut visited = BTreeSet::new();
    let mut seen = BTreeSet::new();
    while let Some(current) = stack.pop() {
        if !visited.insert(current.span.start) {
            continue;
        }
        for property in &current.properties {
            let ObjectPropertyKind::SpreadProperty(spread) = property else {
                continue;
            };
            if let Some(target) = property_target_object(&spread.argument, bindings, &mut seen) {
                stack.push(target);
            } else if spread_omits_key(
                &spread.argument,
                key,
                bindings,
                &BTreeSet::new(),
                devices,
                true,
                &mut seen,
            ) {
                missing.insert(spread.span.start);
            }
        }
    }
    missing
}

/// Whether spreading `expression` cannot define `key`. With `any_value` only the
/// names decide, because a value never adds a name. Without it, the value beside
/// another name must be a plain read too.
pub fn spread_omits_key<'a>(
    expression: &'a Expression<'a>,
    key: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    reassigned: &BTreeSet<String>,
    devices: &DeviceNames,
    any_value: bool,
    seen: &mut BTreeSet<String>,
) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::ConditionalExpression(choice) => {
                if !is_pure_read(&choice.test) {
                    return false;
                }
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                if !is_pure_read(&logical.left) {
                    return false;
                }
                pending.push(&logical.right);
            }
            Expression::NullLiteral(_) => {}
            Expression::BooleanLiteral(value) if !value.value => {}
            Expression::Identifier(id)
                if id.name == "undefined"
                    && !bindings.contains_key("undefined")
                    && !reassigned.contains("undefined") => {}
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if reassigned.contains(name) || !seen.insert(name.to_string()) {
                    return false;
                }
                let ok = bindings.get(name).is_some_and(|bound| {
                    spread_omits_key(bound, key, bindings, reassigned, devices, any_value, seen)
                });
                seen.remove(name);
                if !ok {
                    return false;
                }
            }
            Expression::ObjectExpression(object) => {
                if !object_omits_key(object, key, any_value, &mut pending) {
                    return false;
                }
            }
            other if devices.descriptor_omits(other, key, bindings) => {}
            _ => return false,
        }
    }
    true
}

fn property_target_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if !seen.insert(name.to_string()) {
                return None;
            }
            let object = bindings
                .get(name)
                .and_then(|expression| property_target_object(expression, bindings, seen));
            seen.remove(name);
            object
        }
        _ => None,
    }
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) | PropertyKey::StringLiteral(literal) => {
            Some(js_literal(literal).into_owned())
        }
        _ => None,
    }
}

fn object_omits_key<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    any_value: bool,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                let Some(name) = property_key_name(&p.key) else {
                    return false;
                };
                if name == key || !(any_value || is_pure_read(&p.value)) {
                    return false;
                }
            }
            ObjectPropertyKind::SpreadProperty(p) => pending.push(&p.argument),
            ObjectPropertyKind::MethodProperty(_) => return false,
        }
    }
    true
}

fn is_pure_read(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(_)
        | Expression::NullLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::StringLiteral(_) => true,
        Expression::StaticMemberExpression(member) => is_pure_read(&member.object),
        Expression::UnaryExpression(unary)
            if matches!(
                unary.operator,
                UnaryOperator::LogicalNot | UnaryOperator::Typeof
            ) =>
        {
            is_pure_read(&unary.argument)
        }
        Expression::BinaryExpression(bin) => is_pure_read(&bin.left) && is_pure_read(&bin.right),
        Expression::ObjectExpression(object) => object.properties.iter().all(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(p)
                if !p.key.is_computed() && is_pure_read(&p.value))
        }),
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .all(|item| item.as_expression().is_some_and(is_pure_read)),
        _ => false,
    }
}

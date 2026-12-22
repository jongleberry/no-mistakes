use super::derive_support::array_literal_items;
use super::facts::Item;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey,
};
use oxc_semantic::Scoping;
use std::collections::HashSet;

#[derive(Clone)]
pub(super) enum ObjectValuesCall {
    Valid(ObjectTarget),
    Invalid(String),
}

#[derive(Clone)]
pub(super) enum ObjectTarget {
    Binding(String),
    Inline(ObjectSpec),
}

#[derive(Clone)]
pub(super) enum ObjectSpec {
    Valid(Vec<ObjectEntry>),
    Invalid(String),
}

#[derive(Clone)]
pub(super) struct ObjectEntry {
    pub key: String,
    pub value: ObjectValue,
}

#[derive(Clone)]
pub(super) enum ObjectValue {
    Items(Vec<Item>),
    Binding(String),
    Invalid(String),
}

pub(super) fn parse_object_values_flat(
    expr: &Expression<'_>,
    scoping: &Scoping,
) -> Option<ObjectValuesCall> {
    let (call, call_opt) = call_expr(expr)?;
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name.as_str() == "values" && is_object_id(&member.object) {
        return invalid("`Object.values(...)` must be followed by `.flat()` or `.flat(1)`");
    }
    if member.property.name.as_str() != "flat" {
        return None;
    }
    let (values_call, values_opt) = call_expr(&member.object)?;
    let Expression::StaticMemberExpression(values_member) = unwrap_ts_wrappers(&values_call.callee)
    else { return None };
    let Expression::Identifier(object_id) = unwrap_ts_wrappers(&values_member.object) else {
        return None;
    };
    if values_member.property.name.as_str() != "values" || object_id.name.as_str() != "Object" {
        return None;
    }
    if call_opt || member.optional || values_opt || values_member.optional {
        return invalid("optional chaining on `Object.values(...).flat()` is not supported");
    }
    if scoping.get_reference(object_id.reference_id()).symbol_id().is_some() {
        return invalid("`Object` is shadowed, so `Object.values(...).flat()` is not the global method");
    }
    if !is_flat_depth_one(call) {
        return invalid("`.flat()` only supports no arguments or depth `1`");
    }
    let Some(target) = single_arg_expr(&values_call.arguments) else {
        return invalid("`Object.values(...)` must take exactly one argument");
    };
    Some(match target {
        Expression::Identifier(id) => {
            ObjectValuesCall::Valid(ObjectTarget::Binding(id.name.to_string()))
        }
        Expression::ObjectExpression(object) => {
            ObjectValuesCall::Valid(ObjectTarget::Inline(parse_object_spec(object, scoping)))
        }
        _ => ObjectValuesCall::Invalid(
            "`Object.values(...)` argument must be a static object literal or binding name".into(),
        ),
    })
}

fn call_expr<'a, 'b>(expr: &'b Expression<'a>) -> Option<(&'b CallExpression<'a>, bool)> {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => Some((call, call.optional)),
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::CallExpression(call) => Some((call, true)),
            _ => None,
        },
        _ => None,
    }
}

fn invalid(msg: &str) -> Option<ObjectValuesCall> {
    Some(ObjectValuesCall::Invalid(msg.into()))
}

fn single_arg_expr<'a, 'b>(args: &'b [oxc_ast::ast::Argument<'a>]) -> Option<&'b Expression<'a>> {
    match args {
        [arg] => arg.as_expression().map(unwrap_ts_wrappers),
        _ => None,
    }
}

pub(super) fn parse_object_spec(object: &ObjectExpression<'_>, scoping: &Scoping) -> ObjectSpec {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for property in &object.properties {
        let prop = match property {
            ObjectPropertyKind::ObjectProperty(prop) => prop,
            ObjectPropertyKind::MethodProperty(method) => {
                let reason = match static_key(&method.key) {
                    Ok(k) => format!("property `{k}` is a method or accessor, not a static array of string literals"),
                    Err(_) => "method or accessor property is not a static array of string literals".into(),
                };
                return ObjectSpec::Invalid(reason);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let reason = match unwrap_ts_wrappers(&spread.argument) {
                    Expression::Identifier(id) => format!("spread property `...{}` is not supported", id.name),
                    _ => "spread property is not supported".into(),
                };
                return ObjectSpec::Invalid(reason);
            }
        };
        if prop.key.is_computed() {
            let reason = match &prop.key {
                PropertyKey::Identifier(id) => format!("computed property key `[{}]` is not static", id.name),
                _ => "computed property key is not static".into(),
            };
            return ObjectSpec::Invalid(reason);
        }
        let key = match static_key(&prop.key) {
            Ok(key) => key,
            Err(reason) => return ObjectSpec::Invalid(reason),
        };
        if key == "__proto__" {
            return ObjectSpec::Invalid("property `__proto__` is not supported".into());
        }
        if !seen.insert(key.clone()) {
            return ObjectSpec::Invalid(format!("duplicate property `{key}` is not supported"));
        }
        let value = property_value(&key, prop, scoping);
        entries.push(ObjectEntry { key, value });
    }
    ObjectSpec::Valid(entries)
}

fn static_key(key: &PropertyKey<'_>) -> Result<String, String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Ok(id.name.to_string()),
        PropertyKey::StaticStringLiteral(lit) | PropertyKey::StringLiteral(lit) => lit
            .value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "property key contains an unpaired surrogate".into()),
        _ => Err("property key is not a static identifier or string literal".into()),
    }
}

fn property_value(
    key: &str,
    prop: &oxc_ast::ast::ObjectProperty<'_>,
    scoping: &Scoping,
) -> ObjectValue {
    match unwrap_ts_wrappers(&prop.value) {
        Expression::Identifier(id) => ObjectValue::Binding(id.name.to_string()),
        Expression::ArrayExpression(array) => match array_literal_items(array, scoping) {
            Some(items) => ObjectValue::Items(items),
            None => ObjectValue::Invalid(format!(
                "property `{key}` is not a static array of string literals"
            )),
        },
        _ => ObjectValue::Invalid(format!(
            "property `{key}` is not a static array of string literals"
        )),
    }
}

fn is_object_id(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id) if id.name.as_str() == "Object")
}

fn is_flat_depth_one(call: &CallExpression<'_>) -> bool {
    match call.arguments.as_slice() {
        [] => true,
        [arg] => matches!(
            arg.as_expression().map(unwrap_ts_wrappers),
            Some(Expression::NumericLiteral(lit)) if lit.value == 1.0
        ),
        _ => false,
    }
}

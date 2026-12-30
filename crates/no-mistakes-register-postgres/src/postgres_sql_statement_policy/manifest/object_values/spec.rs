use super::super::derive_support::array_literal_items;
use super::{ObjectEntry, ObjectSpec, ObjectValue};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};
use oxc_semantic::Scoping;
use std::collections::HashSet;

pub(in super::super) fn parse_object_spec(
    object: &ObjectExpression<'_>,
    scoping: &Scoping,
) -> ObjectSpec {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for property in &object.properties {
        let prop = match property {
            ObjectPropertyKind::ObjectProperty(prop) => prop,
            ObjectPropertyKind::MethodProperty(method) => {
                let reason = match static_key(&method.key) {
                    Ok(k) => format!(
                        "property `{k}` is a method or accessor, not a static array of string literals"
                    ),
                    Err(_) => "method or accessor property is not a static array of string literals"
                        .into(),
                };
                return ObjectSpec::Invalid(reason);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let reason = match unwrap_ts_wrappers(&spread.argument) {
                    Expression::Identifier(id) => {
                        format!("spread property `...{}` is not supported", id.name)
                    }
                    _ => "spread property is not supported".into(),
                };
                return ObjectSpec::Invalid(reason);
            }
        };
        if prop.key.is_computed() {
            let reason = match &prop.key {
                PropertyKey::Identifier(id) => {
                    format!("computed property key `[{}]` is not static", id.name)
                }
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

use super::super::super::{shared, ExprMap};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeSet;

pub(super) fn static_pattern_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &ExprMap<'a>,
    reassigned: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if reassigned.contains(name) || !seen.insert(name.to_string()) {
                return None;
            }
            let resolved = bindings
                .get(name)
                .and_then(|bound| static_pattern_object(bound, bindings, reassigned, seen));
            seen.remove(name);
            resolved
        }
        _ => None,
    }
}

pub(super) fn static_property_expression<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &ExprMap<'a>,
    reassigned: &BTreeSet<String>,
) -> Option<&'a Expression<'a>> {
    let mut seen = BTreeSet::new();
    match lookup_property(object, name, bindings, reassigned, &mut seen) {
        Lookup::Value(expression) => Some(expression),
        Lookup::Missing | Lookup::Invalidated => None,
    }
}

pub(super) fn static_local_member<'a>(
    root: &str,
    chain: &[String],
    bindings: &ExprMap<'a>,
    reassigned: &BTreeSet<String>,
) -> Option<&'a Expression<'a>> {
    if reassigned.contains(root) {
        return None;
    }
    let mut current = *bindings.get(root)?;
    for name in chain {
        let mut seen = BTreeSet::new();
        let object = static_pattern_object(current, bindings, reassigned, &mut seen)?;
        current = static_property_expression(object, name, bindings, reassigned)?;
    }
    Some(current)
}

enum Lookup<'a> {
    Missing,
    Value(&'a Expression<'a>),
    Invalidated,
}

fn lookup_property<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &ExprMap<'a>,
    reassigned: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
) -> Lookup<'a> {
    let mut found = Lookup::Missing;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) if prop.key.is_computed() => {
                found = Lookup::Invalidated;
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                if shared::property_key_name(&prop.key).as_deref() == Some(name) {
                    found = Lookup::Value(&prop.value);
                }
            }
            ObjectPropertyKind::MethodProperty(prop) => {
                if shared::property_key_name(&prop.key).as_deref() == Some(name) {
                    found = Lookup::Invalidated;
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let Some(nested) =
                    static_pattern_object(&spread.argument, bindings, reassigned, seen)
                else {
                    found = Lookup::Invalidated;
                    continue;
                };
                match lookup_property(nested, name, bindings, reassigned, seen) {
                    Lookup::Missing => {}
                    Lookup::Value(expression) => found = Lookup::Value(expression),
                    Lookup::Invalidated => found = Lookup::Invalidated,
                }
            }
        }
    }
    found
}

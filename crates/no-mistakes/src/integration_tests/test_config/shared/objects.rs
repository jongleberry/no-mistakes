use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::{BTreeMap, BTreeSet};

use super::property_key_name;

mod exports;
pub(in crate::integration_tests) use exports::default_export_object;

pub(in crate::integration_tests) fn expression_config_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expression) {
        Expression::CallExpression(call) => call
            .arguments
            .first()
            .and_then(|argument| argument_config_object(argument, bindings, seen)),
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(identifier) => {
            identifier_config_object(identifier.name.as_str(), bindings, seen)
        }
        _ => None,
    }
}

pub(super) fn argument_config_object<'a>(
    argument: &'a Argument<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    match argument {
        Argument::CallExpression(call) => call
            .arguments
            .first()
            .and_then(|argument| argument_config_object(argument, bindings, seen)),
        Argument::ObjectExpression(object) => Some(object),
        Argument::Identifier(identifier) => {
            identifier_config_object(identifier.name.as_str(), bindings, seen)
        }
        Argument::ParenthesizedExpression(parenthesized) => {
            expression_config_object(&parenthesized.expression, bindings, seen)
        }
        _ => None,
    }
}

pub(super) fn identifier_config_object<'a>(
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    if !seen.insert(name.to_string()) {
        return None;
    }
    let object = bindings
        .get(name)
        .and_then(|expression| expression_config_object(expression, bindings, seen));
    seen.remove(name);
    object
}

pub(in crate::integration_tests) fn property_expression_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    match property_lookup_deep(object, name, bindings) {
        PropertyLookup::Value(expression) => Some(expression),
        PropertyLookup::Missing | PropertyLookup::Invalidated => None,
    }
}

pub(in crate::integration_tests) fn property_lookup_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> PropertyLookup<'a> {
    let mut seen = BTreeSet::new();
    property_expression_deep_inner(object, name, bindings, &mut seen)
}

pub(in crate::integration_tests) enum PropertyLookup<'a> {
    Missing,
    Value(&'a Expression<'a>),
    Invalidated,
}

fn property_expression_deep_inner<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> PropertyLookup<'a> {
    let mut found = PropertyLookup::Missing;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.key.is_computed() {
                    continue;
                }
                if property_key_name(&property.key).as_deref() == Some(name) {
                    found = PropertyLookup::Value(&property.value);
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                if property_key_name(&property.key).as_deref() == Some(name) {
                    found = PropertyLookup::Invalidated;
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(object) = expression_config_object(&spread.argument, bindings, seen) {
                    match property_expression_deep_inner(object, name, bindings, seen) {
                        PropertyLookup::Missing => {}
                        PropertyLookup::Value(expression) => {
                            found = PropertyLookup::Value(expression);
                        }
                        PropertyLookup::Invalidated => found = PropertyLookup::Invalidated,
                    }
                } else if matches!(found, PropertyLookup::Invalidated) {
                    found = PropertyLookup::Missing;
                }
            }
        }
    }
    found
}

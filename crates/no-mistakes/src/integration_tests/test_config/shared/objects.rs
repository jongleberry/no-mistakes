use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::{BTreeMap, BTreeSet};

use super::property_key_name;

mod conditional;
mod exports;
pub(crate) use conditional::omitted_spread_starts;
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

fn property_target_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
    unwrap_calls: bool,
) -> Option<&'a ObjectExpression<'a>> {
    if unwrap_calls {
        return expression_config_object(expression, bindings, seen);
    }
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if !seen.insert(name.to_string()) {
                return None;
            }
            let object = bindings
                .get(name)
                .and_then(|expression| property_target_object(expression, bindings, seen, false));
            seen.remove(name);
            object
        }
        _ => None,
    }
}

pub(in crate::integration_tests) fn property_expression_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    match property_lookup_deep(object, name, bindings) {
        PropertyLookup::Value(expression) => Some(expression),
        PropertyLookup::Missing
        | PropertyLookup::Invalidated(_)
        | PropertyLookup::OpaqueSpread(_) => None,
    }
}

pub(in crate::integration_tests) fn property_lookup_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> PropertyLookup<'a> {
    let mut seen = BTreeSet::new();
    property_expression_deep_inner(object, name, bindings, &mut seen, true)
}

pub(in crate::integration_tests) fn property_lookup_literal_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> PropertyLookup<'a> {
    let mut seen = BTreeSet::new();
    property_expression_deep_inner(object, name, bindings, &mut seen, false)
}

pub(in crate::integration_tests) enum PropertyLookup<'a> {
    Missing,
    Value(&'a Expression<'a>),
    Invalidated(usize),
    OpaqueSpread(Option<usize>),
}

fn property_expression_deep_inner<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
    unwrap_calls: bool,
) -> PropertyLookup<'a> {
    let mut found = PropertyLookup::Missing;
    let mut last_invalidated = None;
    for (index, property) in object.properties.iter().enumerate() {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key_name = property_key_name(&property.key);
                if property.key.is_computed() {
                    if key_name.is_none() {
                        last_invalidated = Some(index);
                        found = PropertyLookup::Invalidated(index);
                        continue;
                    }
                    if unwrap_calls {
                        continue;
                    }
                }
                if key_name.as_deref() == Some(name) {
                    last_invalidated = Some(index);
                    found = PropertyLookup::Value(&property.value);
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                let key_name = property_key_name(&property.key);
                if (property.key.is_computed() && key_name.is_none())
                    || key_name.as_deref() == Some(name)
                {
                    last_invalidated = Some(index);
                    found = PropertyLookup::Invalidated(index);
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(object) =
                    property_target_object(&spread.argument, bindings, seen, unwrap_calls)
                {
                    match property_expression_deep_inner(object, name, bindings, seen, unwrap_calls)
                    {
                        PropertyLookup::Missing => {}
                        PropertyLookup::Value(expression) => {
                            last_invalidated = Some(index);
                            found = PropertyLookup::Value(expression);
                        }
                        PropertyLookup::Invalidated(_) => {
                            last_invalidated = Some(index);
                            found = PropertyLookup::Invalidated(index);
                        }
                        PropertyLookup::OpaqueSpread(_) => {
                            found = PropertyLookup::OpaqueSpread(last_invalidated);
                        }
                    }
                } else if conditional::spread_omits_key(&spread.argument, name, bindings, seen) {
                    continue;
                } else {
                    found = PropertyLookup::OpaqueSpread(last_invalidated);
                }
            }
        }
    }
    found
}

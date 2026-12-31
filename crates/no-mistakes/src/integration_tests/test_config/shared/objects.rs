use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, ObjectExpression};
use std::collections::{BTreeMap, BTreeSet};

mod conditional;
mod exports;
mod lookup;
pub(in crate::integration_tests) use exports::default_export_object;
pub(in crate::integration_tests) use lookup::{
    property_expression_deep, property_lookup_deep, property_lookup_literal_deep, PropertyLookup,
};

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

/// Resolves an expression to an object literal, following identifier bindings
/// without unwrapping `CallExpression`s to their first argument.
pub(in crate::integration_tests) fn plain_config_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    property_target_object(expression, bindings, seen, false)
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

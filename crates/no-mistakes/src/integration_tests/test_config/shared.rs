use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Declaration, Expression, FunctionBody, Program, Statement};
use std::collections::{BTreeMap, BTreeSet};

mod bindings;
mod objects;

pub(in crate::integration_tests) use bindings::{
    binding_pattern_names, declared_body_binding_names, reassigned_program_names,
};

pub(in crate::integration_tests) use super::shared_literals::{
    optional_string, property_key_name, required_string,
};
pub(in crate::integration_tests) use objects::{
    default_export_object, expression_config_object, property_expression_deep,
    property_lookup_deep, property_lookup_literal_deep, PropertyLookup,
};

pub(in crate::integration_tests) fn top_level_object_bindings<'a>(
    program: &'a Program<'a>,
) -> BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = BTreeMap::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(declaration) => Some(declaration),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => Some(declaration),
                _ => None,
            },
            _ => None,
        };
        let Some(declaration) = declaration else {
            continue;
        };
        for declarator in &declaration.declarations {
            let (Some(name), Some(init)) =
                (binding_identifier_name(&declarator.id), &declarator.init)
            else {
                continue;
            };
            bindings.insert(name.to_string(), init);
        }
    }
    bindings
}

pub(in crate::integration_tests) fn function_body_bindings<'a>(
    body: &'a FunctionBody<'a>,
) -> BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = BTreeMap::new();
    for statement in &body.statements {
        let Statement::VariableDeclaration(declaration) = statement else {
            continue;
        };
        for declarator in &declaration.declarations {
            let (Some(name), Some(init)) =
                (binding_identifier_name(&declarator.id), &declarator.init)
            else {
                continue;
            };
            bindings.insert(name.to_string(), init);
        }
    }
    bindings
}

pub(in crate::integration_tests) fn is_array_expression_reference(
    expression: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> bool {
    if matches!(
        unwrap_ts_wrappers(expression),
        Expression::ArrayExpression(_)
    ) {
        return true;
    }
    let Expression::Identifier(identifier) = unwrap_ts_wrappers(expression) else {
        return false;
    };
    bindings
        .get(identifier.name.as_str())
        .is_some_and(|binding| {
            matches!(unwrap_ts_wrappers(binding), Expression::ArrayExpression(_))
        })
}

pub(in crate::integration_tests) fn expression_value<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> &'a Expression<'a> {
    let mut seen = BTreeSet::new();
    expression_value_inner(expression, bindings, &mut seen)
}

fn expression_value_inner<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> &'a Expression<'a> {
    let Expression::Identifier(identifier) = unwrap_ts_wrappers(expression) else {
        return expression;
    };
    if !seen.insert(identifier.name.to_string()) {
        return expression;
    }
    let resolved = bindings
        .get(identifier.name.as_str())
        .map_or(expression, |value| {
            expression_value_inner(value, bindings, seen)
        });
    seen.remove(identifier.name.as_str());
    resolved
}

fn binding_identifier_name<'a>(binding: &'a BindingPattern<'a>) -> Option<&'a str> {
    match binding {
        BindingPattern::BindingIdentifier(identifier) => Some(identifier.name.as_str()),
        _ => None,
    }
}

/// A call can reach module state even without arguments. Trust a callback prefix
/// only when evaluating it cannot invoke user code or write through an alias.
pub(super) fn inert_prefix(body: &FunctionBody<'_>) -> bool {
    matches!(body.statements.split_last(), Some((Statement::ReturnStatement(_), prefix))
        if prefix.iter().all(inert_statement))
}

pub(super) fn inert_statement(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::EmptyStatement(_) => true,
        Statement::VariableDeclaration(vars) if vars.kind.is_const() => {
            vars.declarations.iter().all(|item| {
                binding_identifier_name(&item.id).is_some()
                    && item.init.as_ref().is_some_and(inert_value)
            })
        }
        _ => false,
    }
}

fn inert_value(value: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::Identifier(_) => true,
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .all(|element| element.as_expression().is_some_and(inert_value)),
        Expression::ObjectExpression(object) => object.properties.iter().all(|property| {
            matches!(property, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop)
                if property_key_name(&prop.key).is_some() && inert_value(&prop.value))
        }),
        _ => false,
    }
}

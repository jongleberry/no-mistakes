use crate::playwright::ast;
use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, Expression, ObjectExpression, Program, Statement,
};
use std::collections::{BTreeMap, BTreeSet};

mod properties;
pub use properties::{
    lookup, lookup_skipping, may_override_selection, project_objects, property_expression, Property,
};

pub(super) fn export_expression<'a>(program: &'a Program<'a>) -> Option<&'a Expression<'a>> {
    // Only the last top-level CommonJS assignment survives module initialization.
    program
        .body
        .iter()
        .rev()
        .find_map(|statement| match statement {
            Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression(),
            _ => commonjs_config_expression(statement),
        })
}

pub fn default_export_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<(&'a ObjectExpression<'a>, bool)> {
    let (Expression::ObjectExpression(object), merged) = export_value(program, bindings, |_| true)?
    else {
        return None;
    };
    Some((object, merged))
}

// Keep literal discovery separate from the proof needed to skip an unselected
// config. Both must follow exactly the same aliases and nested calls.
pub(super) fn export_value<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    known: impl Fn(&Expression<'_>) -> bool,
) -> Option<(&'a Expression<'a>, bool)> {
    let mut value = export_expression(program)?;
    let mut seen = BTreeSet::new();
    let mut uncertain = false;
    loop {
        let inner = value.get_inner_expression();
        value = match inner {
            Expression::Identifier(id) if seen.insert(id.name.as_str()) => {
                let Some(binding) = bindings.get(id.name.as_str()) else {
                    return Some((inner, uncertain));
                };
                binding
            }
            Expression::CallExpression(call) => {
                uncertain |=
                    call.arguments.len() != 1 || !known(call.callee.get_inner_expression());
                call.arguments.first()?.as_expression()?
            }
            _ => return Some((inner, uncertain)),
        };
    }
}

pub fn top_level_object_bindings<'a>(
    program: &'a Program<'a>,
) -> BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = BTreeMap::new();
    for statement in &program.body {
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

pub fn binding_identifier_name<'a>(binding: &'a BindingPattern<'a>) -> Option<&'a str> {
    match binding {
        BindingPattern::BindingIdentifier(identifier) => Some(identifier.name.as_str()),
        _ => None,
    }
}

fn commonjs_config_expression<'a>(statement: &'a Statement<'a>) -> Option<&'a Expression<'a>> {
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(assignment) = &statement.expression else {
        return None;
    };
    if assignment_target_path(&assignment.left)
        .as_deref()
        .is_none_or(|parts| parts != ["module", "exports"])
    {
        return None;
    }
    Some(&assignment.right)
}

fn assignment_target_path(target: &AssignmentTarget<'_>) -> Option<Vec<String>> {
    match target {
        AssignmentTarget::StaticMemberExpression(member) => {
            let mut parts = ast::expression_path(&member.object)?;
            parts.push(member.property.name.to_string());
            Some(parts)
        }
        _ => None,
    }
}

fn argument_config_object<'a>(
    argument: &'a Argument<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    match argument {
        Argument::ObjectExpression(object) => Some(object),
        Argument::Identifier(identifier) => {
            identifier_config_object(identifier.name.as_str(), bindings, seen)
        }
        Argument::ParenthesizedExpression(parenthesized) => {
            expression_config_object(&parenthesized.expression, bindings, seen)
        }
        // Unwrap nested wrapper calls such as
        // `defineConfig(createPlaywrightConfig({ ... }))`, where the inner helper
        // receives the config object literal as its first argument. Options added
        // inside the helper body are still invisible to static parsing (which is
        // why `tests.playwright.testIdAttribute` exists), but the literal that is
        // passed through is recovered.
        Argument::CallExpression(call) => call
            .arguments
            .first()
            .and_then(|argument| argument_config_object(argument, bindings, seen)),
        _ => None,
    }
}

pub fn expression_config_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    seen: &mut BTreeSet<String>,
) -> Option<&'a ObjectExpression<'a>> {
    match crate::codebase::ts_source::unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(identifier) => {
            identifier_config_object(identifier.name.as_str(), bindings, seen)
        }
        Expression::CallExpression(call) => call
            .arguments
            .first()
            .and_then(|argument| argument_config_object(argument, bindings, seen)),
        _ => None,
    }
}

fn identifier_config_object<'a>(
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

pub(super) fn projects_line(root: &ObjectExpression<'_>, source: &str) -> u32 {
    use oxc_span::GetSpan;
    let start =
        property_expression(root, "projects").map_or(root.span().start, |value| value.span().start);
    source_line(source, start)
}

pub(super) fn source_line(source: &str, start: u32) -> u32 {
    source[..start as usize]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count() as u32
        + 1
}

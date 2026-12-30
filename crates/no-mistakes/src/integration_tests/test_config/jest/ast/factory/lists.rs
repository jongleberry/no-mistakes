//! A callback can build a list before returning it. Recover straight-line
//! literal additions so an unread local does not match every changed file.
use super::super::super::ast_extract::literal_setup;
use super::super::{JestRawOptions, VitestSetupField};
use super::{changes::Changes, exported_expression, returned_object, shared, unwrap_ts_wrappers};
use crate::codebase::ts_source::line_number;
use crate::integration_tests::{runner_config::record_jest_gap, types::JestGap};
use oxc_ast::ast::{ArrowFunctionBody, Expression, FunctionBody, Program, Statement};
use oxc_span::GetSpan;
use std::{collections::BTreeMap, path::Path};

pub(in super::super) fn apply<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let Some(object) = returned_object(program, bindings) else {
        return;
    };
    let Some(export) = exported_expression(program) else {
        return;
    };
    let body = match unwrap_ts_wrappers(shared::expression_value(export, bindings)) {
        Expression::ArrowFunctionExpression(arrow) => {
            let ArrowFunctionBody::FunctionBody(body) = &arrow.body else {
                return;
            };
            body.as_ref()
        }
        Expression::FunctionExpression(function) => {
            let Some(body) = function.body.as_deref() else {
                return;
            };
            body
        }
        _ => return,
    };
    let locals = shared::function_body_bindings(body);
    let changes = Changes::new(body, bindings);
    for key in [
        "testMatch",
        "testRegex",
        "testPathIgnorePatterns",
        "setupFiles",
        "setupFilesAfterEnv",
        "globalSetup",
        "roots",
        "projects",
    ] {
        let Some(value) = shared::property_expression_deep(object, key, bindings) else {
            continue;
        };
        let line = line_number(source, value.span().start) as u32;
        let may_mutate = changes.affects(value);
        if may_mutate {
            record_jest_gap(path, JestGap::Setting(key.to_owned()));
            mark_changed(key, options, path, line, source, value);
        }
        if matches!(key, "roots" | "projects" | "testPathIgnorePatterns")
            || (may_mutate && matches!(key, "testMatch" | "testRegex"))
        {
            continue;
        }
        let Some(values) = literals(body, &locals, value, source, &changes) else {
            continue;
        };
        record_jest_gap(path, JestGap::Setting(key.to_owned()));
        match key {
            "testMatch" => {
                options.test_match = Some(values);
                options.test_match_has_dynamic = false;
                options.set_unread("testMatch", None);
            }
            "testRegex" => {
                options.test_regex = Some(values);
                options.test_regex_has_dynamic = false;
                options.set_unread("testRegex", None);
            }
            _ => {
                let field = match key {
                    "globalSetup" => VitestSetupField::GlobalSetup,
                    "setupFilesAfterEnv" => VitestSetupField::SetupFilesAfterEnv,
                    _ => VitestSetupField::SetupFiles,
                };
                let setups = if key == "globalSetup" {
                    &mut options.global_setup
                } else {
                    &mut options.setup_files
                };
                setups.retain(|dep| dep.field != field);
                setups.extend(
                    values
                        .into_iter()
                        .map(|s| literal_setup(field, s, path, line)),
                );
            }
        }
    }
}

fn mark_changed(
    key: &str,
    options: &mut JestRawOptions,
    path: &Path,
    line: u32,
    source: &str,
    value: &Expression<'_>,
) {
    // Clearing the configured matcher restores Jest defaults. A dynamic
    // matcher instead admits every file, including unrelated non-tests.
    match key {
        "testMatch" => {
            options.test_match = None;
            options.test_match_has_dynamic = false;
            options.test_match_lines.clear();
            options.set_unread("testMatch", Some((path, line)));
        }
        "testRegex" => {
            options.test_regex = None;
            options.test_regex_has_dynamic = false;
            options.set_unread("testRegex", Some((path, line)));
        }
        "testPathIgnorePatterns" => options.test_path_ignore_patterns = None,
        "roots" => {
            options.roots = None;
            options.roots_unread = true;
        }
        "projects" => {
            options
                .projects
                .get_or_insert_default()
                .push(super::super::JestProjectEntry::Dynamic { line });
            options.partly_read = true;
        }
        _ => {
            let unread = super::super::setup::unread(Some(key), source, value, path, line);
            super::super::setup::add(options, unread);
        }
    }
}

fn literals(
    body: &FunctionBody<'_>,
    locals: &BTreeMap<String, &Expression<'_>>,
    value: &Expression<'_>,
    source: &str,
    changes: &Changes,
) -> Option<Vec<String>> {
    let (value, index) = match unwrap_ts_wrappers(value) {
        Expression::ComputedMemberExpression(member) => {
            let Expression::NumericLiteral(index) = &member.expression else {
                return None;
            };
            (&member.object, Some(index.value as usize))
        }
        value => (value, None),
    };
    let Expression::Identifier(id) = value else {
        return None;
    };
    if changes.used_in_initializer(id.name.as_str()) {
        return None;
    }
    let Expression::ArrayExpression(array) = locals.get(id.name.as_str())? else {
        return None;
    };
    let mut values = array
        .elements
        .iter()
        .map(|item| shared::optional_string(item.as_expression()?, source))
        .collect::<Option<Vec<_>>>()?;
    let (_, prefix) = body.statements.split_last()?;
    for statement in prefix {
        if matches!(statement, Statement::VariableDeclaration(_)) {
            continue;
        }
        let Statement::ExpressionStatement(stmt) = statement else {
            return None;
        };
        let Expression::CallExpression(call) = &stmt.expression else {
            return None;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        if !member.object.is_specific_id(id.name.as_str()) || member.property.name != "push" {
            return None;
        }
        for arg in &call.arguments {
            values.push(shared::optional_string(arg.as_expression()?, source)?);
        }
    }
    match index {
        Some(i) => Some(vec![values.get(i)?.clone()]),
        None => Some(values),
    }
}

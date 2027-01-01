//! A callback can build a list before returning it. Recover straight-line
//! literal additions so an unread local does not match every changed file.
use super::super::super::ast_extract::literal_setup;
use super::super::{JestRawOptions, VitestSetupField};
use super::{shared, unwrap_ts_wrappers};
use crate::codebase::ts_source::line_number;
use crate::integration_tests::{runner_config::record_jest_gap, types::JestGap};
use oxc_ast::ast::{Expression, FunctionBody, ObjectExpression, Statement};
use oxc_span::GetSpan;
use std::{collections::BTreeMap, path::Path};

pub(super) const SETTINGS: &[&str] = &[
    "testMatch",
    "testRegex",
    "testPathIgnorePatterns",
    "setupFiles",
    "setupFilesAfterEnv",
    "globalSetup",
    "rootDir",
    "globalTeardown",
    "moduleNameMapper",
    "displayName",
    "testTimeout",
    "roots",
    "projects",
];

pub(in super::super) fn apply<'a>(
    body: &'a FunctionBody<'a>,
    object: &'a ObjectExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
    changed: bool,
) {
    if !changed {
        // Warn when a multi-statement callback can narrow the default scope.
        if body.statements.len() > 1
            && (options.test_match.is_some()
                || options.test_regex.is_some()
                || options.test_path_ignore_patterns.is_some()
                || options.root_dir.is_some()
                || options.roots.is_some()
                || options.projects.is_some()
                || !options.module_name_mapper.is_empty())
        {
            record_jest_gap(path, JestGap::CallbackScope);
        }
        return;
    }
    // Readable fields are evidence for inclusion, never for ruling out
    // candidates that an unread callback would have selected.
    options.partly_read = true;
    options.callback_defaults = true;
    let mut warned = false;
    options.root_dir = None;
    options.roots = None;
    options.test_path_ignore_patterns = None;
    options.test_match_has_dynamic = false;
    options.test_regex_has_dynamic = false;
    for &key in SETTINGS {
        let Some(value) = shared::property_expression_deep(object, key, bindings) else {
            continue;
        };
        let line = line_number(source, value.span().start) as u32;
        warned = true;
        record_jest_gap(path, JestGap::Setting(key.to_owned()));
        match key {
            "testMatch" | "testRegex" => {
                if let Some(values) = literals(body, bindings, value, source) {
                    if key == "testMatch" {
                        options.test_match = Some(values);
                    } else {
                        options.test_regex = Some(values);
                    }
                }
                options.set_unread(key, Some((path, line)));
            }
            "testPathIgnorePatterns" => {}
            "rootDir" => {
                options.set_unread(key, Some((path, line)));
            }
            "roots" => {
                options.roots_unread = true;
            }
            "projects" => options
                .projects
                .get_or_insert_default()
                .push(super::super::JestProjectEntry::Dynamic { line }),
            "moduleNameMapper" => {
                options.mapper_unread = true;
                options.unread_mapper_patterns = None;
            }
            "displayName" => options.display_name = None,
            "testTimeout" => options.deadlines.case = None,
            _ => {
                let Some(values) = literals(body, bindings, value, source) else {
                    let unread = super::super::setup::unread(Some(key), source, value, path, line);
                    super::super::setup::add(options, unread);
                    continue;
                };
                let field = match key {
                    "globalSetup" => VitestSetupField::GlobalSetup,
                    "globalTeardown" => VitestSetupField::GlobalTeardown,
                    "setupFilesAfterEnv" => VitestSetupField::SetupFilesAfterEnv,
                    _ => VitestSetupField::SetupFiles,
                };
                options.setup_files.retain(|dep| dep.field != field);
                options.global_setup.retain(|dep| dep.field != field);
                super::super::setup::add(
                    options,
                    values
                        .into_iter()
                        .map(|s| literal_setup(field, s, path, line)),
                );
            }
        }
    }
    if !warned {
        crate::integration_tests::runner_config::record_unresolved_jest_config(
            path,
            line_number(source, object.span.start) as u32,
        );
    }
}

fn literals(
    body: &FunctionBody<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    value: &Expression<'_>,
    source: &str,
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
    let Expression::ArrayExpression(array) = bindings.get(id.name.as_str())? else {
        return None;
    };
    let mut values = array
        .elements
        .iter()
        .map(|item| shared::optional_string(item.as_expression()?, source))
        .collect::<Option<Vec<_>>>()?;
    let (_, prefix) = body.statements.split_last()?;
    for statement in prefix {
        if shared::inert_statement(statement) {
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

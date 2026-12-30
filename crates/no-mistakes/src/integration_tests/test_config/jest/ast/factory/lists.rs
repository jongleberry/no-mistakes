//! A callback can build a list before returning it. Recover straight-line
//! literal additions so an unread local does not match every changed file.
use super::super::super::ast_extract::literal_setup;
use super::super::{JestRawOptions, VitestSetupField};
use super::{exported_expression, returned_object, shared, unwrap_ts_wrappers};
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
    for key in [
        "testMatch",
        "testRegex",
        "setupFiles",
        "setupFilesAfterEnv",
        "globalSetup",
    ] {
        let Some(value) = shared::property_expression_deep(object, key, bindings) else {
            continue;
        };
        let Some(values) = literals(body, &locals, value, source) else {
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
                let line = line_number(source, value.span().start) as u32;
                setups.extend(
                    values
                        .into_iter()
                        .map(|s| literal_setup(field, s, path, line)),
                );
            }
        }
    }
}

fn literals(
    body: &FunctionBody<'_>,
    locals: &BTreeMap<String, &Expression<'_>>,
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

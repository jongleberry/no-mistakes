//! Options that a config sets after its object is built, as in `config.testMatch = [...]`.

mod others;
mod unread;

use self::others::Others;
use self::unread::Unread;
use super::spreads::Scope;
use super::{apply_property, factory, setup, shared, unwrap_ts_wrappers, JestRawOptions};
use crate::codebase::ts_source::line_number;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use anyhow::Result;
use oxc_ast::ast::{AssignmentOperator, Expression, MemberExpression, Program, Statement};
use oxc_ast_visit::Visit;
use std::collections::{BTreeMap, BTreeSet};

/// An assigned `rootDir` is only marked as unread: a plan keeps the folder that it has.
const ROOT_DIR: &str = "rootDir";
const KEYS: [&str; 13] = [
    "transform",
    "preset",
    "transformIgnorePatterns",
    "moduleNameMapper",
    "testEnvironment",
    "testEnvironmentOptions",
    "testMatch",
    "testRegex",
    "setupFiles",
    "setupFilesAfterEnv",
    "globalSetup",
    "globalTeardown",
    ROOT_DIR,
];

/// Adds the plain top-level assignments and `Object.assign` statements on the config called
/// `names` to what was read. Any other write to one of `KEYS` is a gap, but `rootDir` is only
/// marked as unread. Returns the first unread assignment to `projects` or `roots`, or nested
/// `Object.assign`, using the target file's own source, expression, and line.
pub(super) fn apply(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<
    Option<(
        u32,
        Vec<crate::integration_tests::types::VitestSetupDependency>,
    )>,
> {
    let mut applied = BTreeSet::new();
    for statement in &program.body {
        let Statement::ExpressionStatement(statement) = statement else {
            continue;
        };
        if let Some(span) = super::assign::try_apply_object_assign_stmt(
            &statement.expression,
            names,
            bindings,
            source,
            scope,
            options,
        )? {
            applied.insert(span);
            continue;
        }
        if super::assign::as_object_assign(&statement.expression).is_some() {
            continue;
        }
        let Expression::AssignmentExpression(assignment) = &statement.expression else {
            continue;
        };
        let Some(member) = assignment.left.as_member_expression().filter(|member| {
            assignment.operator == AssignmentOperator::Assign && is_config(member.object(), names)
        }) else {
            continue;
        };
        if let Some(key) = option_key(member).filter(|key| *key != ROOT_DIR) {
            let value = shared::expression_value(&assignment.right, bindings);
            // These assignments replace the prior value, even for empty maps or lists.
            if matches!(
                key,
                "moduleNameMapper"
                    | "transform"
                    | "preset"
                    | "transformIgnorePatterns"
                    | "testEnvironment"
                    | "testEnvironmentOptions"
            ) {
                apply_property(key, value, bindings, source, scope, options)?;
                applied.insert(assignment.span.start);
                continue;
            }
            let mut one = JestRawOptions::default();
            apply_property(key, value, bindings, source, scope, &mut one)?;
            if one.test_match_has_dynamic || one.test_regex_has_dynamic {
                one.widen_for_plan = true;
                one.test_match_has_dynamic = false;
                one.test_regex_has_dynamic = false;
                if one.test_match.as_ref().is_some_and(Vec::is_empty) {
                    one.test_match = None;
                }
            }
            options.add(one);
            applied.insert(assignment.span.start);
        }
    }
    let mut others = Others {
        names,
        source,
        path: scope.path,
        applied,
        found: Vec::new(),
        changed: None,
    };
    others.visit_program(program);
    for unread in others.found {
        if unread.key != Some(ROOT_DIR) {
            record_unresolved_jest_config(scope.path, unread.line);
        }
        unread.mark(options);
    }
    Ok(others.changed)
}

/// The names of the exported object in `program`. `module.exports` needs no name.
pub(super) fn exported_names(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut next = factory::exported_expression(program);
    while let Some(expression) = next {
        next = match unwrap_ts_wrappers(expression) {
            Expression::Identifier(identifier) => {
                let name = identifier.name.to_string();
                let value = bindings.get(&name).copied();
                if names.insert(name) {
                    value
                } else {
                    None
                }
            }
            Expression::CallExpression(call) => call
                .arguments
                .first()
                .and_then(|first| first.as_expression()),
            other => factory::returned_expression(other),
        };
    }
    names
}

pub(super) fn is_config(value: &Expression<'_>, names: &BTreeSet<String>) -> bool {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(identifier) => names.contains(identifier.name.as_str()),
        Expression::StaticMemberExpression(object) => {
            object.object.is_specific_id("module") && object.property.name == "exports"
        }
        _ => false,
    }
}

fn option_key(member: &MemberExpression<'_>) -> Option<&'static str> {
    let name = member.static_property_name()?;
    KEYS.into_iter().find(|key| name == *key)
}

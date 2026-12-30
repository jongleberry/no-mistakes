//! Options that a config sets after its object is built, as in `config.testMatch = [...]`.

mod unread;

use self::unread::Unread;
use super::spreads::Scope;
use super::{apply_property, factory, setup, shared, unwrap_ts_wrappers, JestRawOptions};
use crate::codebase::ts_source::line_number;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use anyhow::Result;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, CallExpression, Expression, MemberExpression,
    Program, Statement,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// An assigned `rootDir` is only marked as unread: a plan keeps the folder that it has.
const ROOT_DIR: &str = "rootDir";
const KEYS: [&str; 8] = [
    "moduleNameMapper",
    "testMatch",
    "testRegex",
    "setupFiles",
    "setupFilesAfterEnv",
    "globalSetup",
    "globalTeardown",
    ROOT_DIR,
];

/// Adds the plain top-level assignments to the config called `names` to what was read. Any
/// other to one of `KEYS` is a gap, but `rootDir` is only marked as unread. Returns whether
/// `Object.assign` or assigned `projects` or `roots` change the config too: these are not read.
pub(super) fn apply(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let mut applied = BTreeSet::new();
    for statement in &program.body {
        let Statement::ExpressionStatement(statement) = statement else {
            continue;
        };
        if let Some(call) = super::assign::as_object_assign(&statement.expression) {
            if call.arguments.first().and_then(|f| f.as_expression()).is_some_and(|t| is_config(t, names)) {
                super::assign::apply_object_assign_sources(call, bindings, source, scope, &mut BTreeSet::new(), options)?;
                applied.insert(call.span.start);
            }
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
            // A mapper assignment replaces the entire ordered map, including an empty one.
            if key == "moduleNameMapper" {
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
        changed: false,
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

struct Others<'n> {
    names: &'n BTreeSet<String>,
    source: &'n str,
    path: &'n Path,
    applied: BTreeSet<u32>,
    found: Vec<Unread>,
    changed: bool,
}

impl<'a> Visit<'a> for Others<'_> {
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let Some(member) = assignment.left.as_member_expression() {
            let name = member.static_property_name();
            self.changed |= name.is_some_and(|name| name == "projects" || name == "roots")
                && is_config(member.object(), self.names);
            let key = option_key(member)
                .filter(|key| *key != "moduleNameMapper" || is_config(member.object(), self.names));
            let computed =
                member.static_property_name().is_none() && is_config(member.object(), self.names);
            if (key.is_some() || computed) && !self.applied.contains(&assignment.span.start) {
                let line = line_number(self.source, assignment.span.start) as u32;
                self.found.push(Unread {
                    key,
                    path: self.path.to_path_buf(),
                    line,
                    setups: setup::unread(key, self.source, &assignment.right, self.path, line),
                });
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !self.applied.contains(&call.span.start) {
            if let Expression::StaticMemberExpression(callee) = unwrap_ts_wrappers(&call.callee) {
                let target = call
                    .arguments
                    .first()
                    .and_then(|first| first.as_expression());
                self.changed |= callee.object.is_specific_id("Object")
                    && callee.property.name == "assign"
                    && target.is_some_and(|target| is_config(target, self.names));
            }
        }
        walk::walk_call_expression(self, call);
    }
}

use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, AssignmentTarget, CallExpression, Expression, Statement};
use std::collections::{BTreeMap, BTreeSet};

use super::object::object_evidence;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TestBlockEvidence {
    Present,
    Absent,
    Inconclusive,
}

impl TestBlockEvidence {
    pub(super) fn join(self, other: Self) -> Self {
        if other == Self::Absent {
            self
        } else {
            other
        }
    }
}

pub(super) type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

pub(super) fn exported_config_evidence<'a>(
    statement: &'a Statement<'a>,
    bindings: &Bindings<'a>,
) -> Option<TestBlockEvidence> {
    if let Statement::ExportDefaultDeclaration(export) = statement {
        return Some(
            export
                .declaration
                .as_expression()
                .map_or(TestBlockEvidence::Inconclusive, |expression| {
                    config_evidence(expression, bindings, &mut BTreeSet::new())
                }),
        );
    }
    commonjs_config_evidence(statement, bindings)
}

fn commonjs_config_evidence<'a>(
    statement: &'a Statement<'a>,
    bindings: &Bindings<'a>,
) -> Option<TestBlockEvidence> {
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(assignment) = &statement.expression else {
        return None;
    };
    if assignment_target_path(&assignment.left).is_none_or(|parts| parts != ["module", "exports"]) {
        return None;
    }
    Some(config_evidence(
        &assignment.right,
        bindings,
        &mut BTreeSet::new(),
    ))
}

fn assignment_target_path(target: &AssignmentTarget<'_>) -> Option<Vec<String>> {
    let AssignmentTarget::StaticMemberExpression(member) = target else {
        return None;
    };
    let mut parts = crate::ast::expression_path(&member.object)?;
    parts.push(member.property.name.to_string());
    Some(parts)
}

fn config_evidence<'a>(
    expression: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    seen: &mut BTreeSet<String>,
) -> TestBlockEvidence {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => object_evidence(object, bindings, seen),
        Expression::Identifier(identifier) => {
            identifier_evidence(identifier.name.as_str(), bindings, seen, config_evidence)
        }
        Expression::CallExpression(call) => call_evidence(call, bindings, seen),
        Expression::ArrowFunctionExpression(arrow) => arrow
            .body
            .as_expression()
            .map_or(TestBlockEvidence::Inconclusive, |expression| {
                config_evidence(expression, bindings, seen)
            }),
        _ => TestBlockEvidence::Inconclusive,
    }
}

pub(super) fn identifier_evidence<'a>(
    name: &str,
    bindings: &Bindings<'a>,
    seen: &mut BTreeSet<String>,
    evidence: fn(&'a Expression<'a>, &Bindings<'a>, &mut BTreeSet<String>) -> TestBlockEvidence,
) -> TestBlockEvidence {
    if !seen.insert(name.to_string()) {
        return TestBlockEvidence::Inconclusive;
    }
    let resolved = bindings
        .get(name)
        .copied()
        .map_or(TestBlockEvidence::Inconclusive, |bound| {
            evidence(bound, bindings, seen)
        });
    seen.remove(name);
    resolved
}

fn call_evidence<'a>(
    call: &'a CallExpression<'a>,
    bindings: &Bindings<'a>,
    seen: &mut BTreeSet<String>,
) -> TestBlockEvidence {
    let Some(name) = callee_name(&call.callee) else {
        return TestBlockEvidence::Inconclusive;
    };
    if bindings.contains_key(name) {
        return TestBlockEvidence::Inconclusive;
    }
    match name {
        "defineConfig" | "defineProject" => call
            .arguments
            .first()
            .map_or(TestBlockEvidence::Inconclusive, |argument| {
                argument_evidence(argument, bindings, seen)
            }),
        "mergeConfig" => call
            .arguments
            .iter()
            .fold(TestBlockEvidence::Absent, |state, argument| {
                state.join(argument_evidence(argument, bindings, seen))
            }),
        _ => TestBlockEvidence::Inconclusive,
    }
}

fn callee_name<'a>(expression: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

fn argument_evidence<'a>(
    argument: &'a Argument<'a>,
    bindings: &Bindings<'a>,
    seen: &mut BTreeSet<String>,
) -> TestBlockEvidence {
    argument
        .as_expression()
        .map_or(TestBlockEvidence::Inconclusive, |expression| {
            config_evidence(expression, bindings, seen)
        })
}

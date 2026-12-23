use crate::extract::{SetMethod, ValueExpression};
use oxc_ast::ast::{Expression, Statement};
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

#[path = "closed_identifier_some_guard.rs"]
mod some;
pub(super) use some::some_subject;

pub(super) fn value(value: &ValueExpression) -> Option<(String, usize, Vec<String>)> {
    match value {
        ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } => Some((name.clone(), *scope, Vec::new())),
        ValueExpression::Member(base, key) => {
            let (name, scope, mut members) = self::value(base)?;
            members.push(key.clone());
            Some((name, scope, members))
        }
        _ => None,
    }
}

pub(super) fn expression(expr: &Expression<'_>) -> Option<()> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(_) => Some(()),
        Expression::StaticMemberExpression(member) if !member.optional => {
            expression(&member.object)
        }
        Expression::ComputedMemberExpression(member) if !member.optional => {
            super::super::literal_string(&member.expression)?;
            expression(&member.object)
        }
        _ => None,
    }
}

pub(super) fn closed_set_guards<'a>(
    statement: &'a Statement<'a>,
    mut visit: impl FnMut(&'a oxc_ast::ast::CallExpression<'a>),
) {
    let Statement::IfStatement(branch) = statement else {
        return;
    };
    if branch.alternate.is_some()
        || super::super::super::completion::statement_completes(&branch.consequent)
    {
        return;
    }
    // Execution goes on past the `if` only when its test is false.
    implied_memberships(&branch.test, false, &mut visit);
}

/// Visits each membership test that must have passed when `expr` is `outcome`:
/// an operand of `&&` when true, a negated operand of `||` when false.
pub(super) fn implied_memberships<'a>(
    expr: &'a Expression<'a>,
    outcome: bool,
    visit: &mut impl FnMut(&'a oxc_ast::ast::CallExpression<'a>),
) {
    let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Expression::LogicalExpression(logical) = expr {
        let every_operand = if outcome {
            LogicalOperator::And
        } else {
            LogicalOperator::Or
        };
        if logical.operator == every_operand {
            implied_memberships(&logical.left, outcome, visit);
            implied_memberships(&logical.right, outcome, visit);
        }
        return;
    }
    let call = if outcome {
        membership(expr)
    } else {
        negated(expr).and_then(membership)
    };
    if let Some(call) = call {
        visit(call);
    }
}

fn negated<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    match expr {
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
            Some(&unary.argument)
        }
        _ => None,
    }
}

fn membership<'a>(expr: &'a Expression<'a>) -> Option<&'a oxc_ast::ast::CallExpression<'a>> {
    let call = super::super::plain_call(expr)?;
    if call.arguments.len() != 1 {
        return None;
    }
    if some_subject(call).is_some() {
        return Some(call);
    }
    let mut argument = call.arguments[0].as_expression()?;
    while let Expression::ParenthesizedExpression(parenthesized) = argument {
        argument = &parenthesized.expression;
    }
    if matches!(
        argument,
        Expression::TSAsExpression(_)
            | Expression::TSTypeAssertion(_)
            | Expression::TSSatisfiesExpression(_)
    ) {
        return None;
    }
    expression(argument)?;
    let Expression::StaticMemberExpression(member) =
        crate::syntax_helpers::unwrap_ts_wrappers(&call.callee)
    else {
        return None;
    };
    match member.property.name.as_str() {
        "has" | "includes" => {}
        _ => return None,
    }
    Some(call)
}

/// The named collection a membership call reads, and how it reads it.
pub(super) fn collection(call: &oxc_ast::ast::CallExpression<'_>) -> Option<(String, SetMethod)> {
    let Expression::StaticMemberExpression(member) =
        crate::syntax_helpers::unwrap_ts_wrappers(&call.callee)
    else {
        return None;
    };
    let method = if member.property.name == "has" {
        SetMethod::Has
    } else {
        SetMethod::Includes
    };
    Some((identifier_name(&member.object)?, method))
}

pub(super) fn identifier_name(expr: &Expression<'_>) -> Option<String> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}

pub(super) fn write_overlaps(written: &[Option<String>], guarded: &[String]) -> bool {
    written
        .iter()
        .zip(guarded)
        .all(|(written, guarded)| written.as_ref().is_none_or(|written| written == guarded))
}

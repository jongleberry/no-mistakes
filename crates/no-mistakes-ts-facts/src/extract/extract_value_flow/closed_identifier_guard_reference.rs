use crate::extract::{SetMethod, ValueExpression};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

#[path = "closed_identifier_guard_paths.rs"]
mod paths;
#[path = "closed_identifier_some_guard.rs"]
mod some;
pub(super) use paths::{coalesce_target, expression};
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

/// Visits the membership tests that bound a value when `expr` is `outcome`: an
/// operand of `&&` when true, a negated operand of `||` when false, and a negated
/// operand of a false `&&` whose other operand tests that the same path is present.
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
        } else if !outcome && logical.operator == LogicalOperator::And {
            for (guard, check) in [
                (&logical.left, &logical.right),
                (&logical.right, &logical.left),
            ] {
                if let Some(call) = negated(check).and_then(membership) {
                    let arg = call.arguments[0].as_expression();
                    let target = arg
                        .and_then(paths::coalesce_target)
                        .or(arg)
                        .and_then(paths::path_of);
                    if target.is_some() && target == paths::presence_path(guard) {
                        visit(call);
                    }
                }
            }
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
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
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
    let arg = call.arguments[0].as_expression()?;
    if paths::expression(arg).is_none() && paths::coalesce_target(arg).is_none() {
        return None;
    }
    collection(call).map(|_| call)
}

/// The named collection a membership call reads, and how it reads it.
pub(super) fn collection(call: &oxc_ast::ast::CallExpression<'_>) -> Option<(String, SetMethod)> {
    let Expression::StaticMemberExpression(member) =
        crate::syntax_helpers::unwrap_ts_wrappers(&call.callee)
    else {
        return None;
    };
    let method = match member.property.name.as_str() {
        "has" => SetMethod::Has,
        "includes" | "some" => SetMethod::Includes,
        _ => return None,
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

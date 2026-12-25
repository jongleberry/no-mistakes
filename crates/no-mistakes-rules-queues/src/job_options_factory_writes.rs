//! Names that a factory body writes to before it constructs the queue.
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression};

/// `options = ...` or `options.defaultJobOptions ??= ...`.
pub(super) fn assigned_name<'e>(target: &'e AssignmentTarget<'_>) -> Option<&'e str> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => Some(id.name.as_str()),
        AssignmentTarget::StaticMemberExpression(member) => root_name(&member.object),
        AssignmentTarget::ComputedMemberExpression(member) => root_name(&member.object),
        _ => None,
    }
}

/// `Object.assign(options, ...)`.
pub(super) fn merged_name<'e>(call: &'e CallExpression<'_>) -> Option<&'e str> {
    let Expression::StaticMemberExpression(callee) = &call.callee else {
        return None;
    };
    let is_assign = callee.property.name == "assign"
        && matches!(&callee.object, Expression::Identifier(id) if id.name == "Object");
    if !is_assign {
        return None;
    }
    root_name(call.arguments.first()?.as_expression()?)
}

fn root_name<'e>(expr: &'e Expression<'_>) -> Option<&'e str> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) => root_name(&member.object),
        Expression::ComputedMemberExpression(member) => root_name(&member.object),
        _ => None,
    }
}

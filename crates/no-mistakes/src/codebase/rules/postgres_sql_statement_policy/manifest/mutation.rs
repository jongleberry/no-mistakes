use oxc_ast::ast::{AssignmentTarget, Expression, Program, Statement};
use std::collections::HashSet;

/// Names that a top-level statement assigns to, or mutates through a member
/// write or an array-mutating call, after their declaration.
pub(super) fn mutated_names(program: &Program<'_>) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in &program.body {
        let Statement::ExpressionStatement(statement) = statement else {
            continue;
        };
        let name = match &statement.expression {
            Expression::AssignmentExpression(assignment) => target_name(&assignment.left),
            Expression::CallExpression(call) => call_target(call),
            _ => None,
        };
        names.extend(name.map(str::to_string));
    }
    names
}

fn target_name<'a>(target: &'a AssignmentTarget<'a>) -> Option<&'a str> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => Some(identifier.name.as_str()),
        AssignmentTarget::ComputedMemberExpression(member) => identifier_name(&member.object),
        AssignmentTarget::StaticMemberExpression(member) => identifier_name(&member.object),
        _ => None,
    }
}

fn call_target<'a>(call: &'a oxc_ast::ast::CallExpression<'a>) -> Option<&'a str> {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    matches!(
        member.property.name.as_str(),
        "copyWithin" | "fill" | "pop" | "push" | "reverse" | "shift" | "sort" | "splice" | "unshift"
    )
    .then(|| identifier_name(&member.object))
    .flatten()
}

fn identifier_name<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match expr {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        _ => None,
    }
}

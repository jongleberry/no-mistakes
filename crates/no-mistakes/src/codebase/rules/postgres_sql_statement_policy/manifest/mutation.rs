use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, Program, UpdateExpression,
};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

/// Names that are assigned to, or mutated through a member write or an
/// array-mutating call, anywhere in the module: export declarations,
/// initializers, nested blocks, conditionals, loops and function bodies.
/// Whether such code runs is undecidable, so any occurrence disqualifies the
/// binding rather than guessing.
pub(super) fn mutated_names(program: &Program<'_>) -> HashSet<String> {
    let mut scan = Scan::default();
    scan.visit_program(program);
    scan.names
}

#[derive(Default)]
struct Scan {
    names: HashSet<String>,
}

impl<'a> Visit<'a> for Scan {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.names
            .extend(target_name(&expr.left).map(str::to_string));
        oxc_ast_visit::walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if let Some(name) = simple_target_name(&expr.argument) {
            self.names.insert(name.to_string());
        }
        oxc_ast_visit::walk::walk_update_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.names.extend(call_target(call).map(str::to_string));
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }
}

fn target_name<'a>(target: &'a AssignmentTarget<'a>) -> Option<&'a str> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => Some(identifier.name.as_str()),
        AssignmentTarget::ComputedMemberExpression(member) => identifier_name(&member.object),
        AssignmentTarget::StaticMemberExpression(member) => identifier_name(&member.object),
        _ => None,
    }
}

fn simple_target_name<'a>(
    target: &'a oxc_ast::ast::SimpleAssignmentTarget<'a>,
) -> Option<&'a str> {
    use oxc_ast::ast::SimpleAssignmentTarget as T;
    match target {
        T::AssignmentTargetIdentifier(identifier) => Some(identifier.name.as_str()),
        T::ComputedMemberExpression(member) => identifier_name(&member.object),
        T::StaticMemberExpression(member) => identifier_name(&member.object),
        _ => None,
    }
}

fn call_target<'a>(call: &'a CallExpression<'a>) -> Option<&'a str> {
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

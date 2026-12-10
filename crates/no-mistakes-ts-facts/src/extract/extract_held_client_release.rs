use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, CallExpression, Expression, SimpleAssignmentTarget, Statement,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn statement_releases(stmt: &Statement<'_>, name: &str) -> bool {
    let mut finder = ReleaseFinder { name, found: false };
    finder.visit_statement(stmt);
    finder.found
}

pub(super) fn release_statement_name<'a>(stmt: &'a Statement<'a>) -> Option<&'a str> {
    let Statement::ExpressionStatement(expr_stmt) = stmt else {
        return None;
    };
    let expr = match unwrap_ts_wrappers(&expr_stmt.expression) {
        Expression::AwaitExpression(await_expr) => unwrap_ts_wrappers(&await_expr.argument),
        other => other,
    };
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    call_release_name(call)
}

pub(super) fn assignment_statement_name<'a>(stmt: &'a Statement<'a>) -> Option<&'a str> {
    let Statement::ExpressionStatement(expr_stmt) = stmt else {
        return None;
    };
    let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(&expr_stmt.expression) else {
        return None;
    };
    assignment_name(&assign.left)
}

fn call_release_name<'a>(call: &'a CallExpression<'a>) -> Option<&'a str> {
    if call.optional {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || member.property.name != "release" {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    Some(id.name.as_str())
}

fn assignment_name<'a>(target: &'a AssignmentTarget<'a>) -> Option<&'a str> {
    let AssignmentTarget::AssignmentTargetIdentifier(id) = target else {
        return None;
    };
    Some(id.name.as_str())
}

struct ReleaseFinder<'a> {
    name: &'a str,
    found: bool,
}

impl<'a> Visit<'a> for ReleaseFinder<'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if call_release_name(call) == Some(self.name) {
            self.found = true;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_assignment_expression(&mut self, assign: &oxc_ast::ast::AssignmentExpression<'a>) {
        if assignment_name(&assign.left) == Some(self.name) {
            self.found = true;
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target {
            if id.name == self.name {
                self.found = true;
            }
        }
        walk::walk_simple_assignment_target(self, target);
    }
}

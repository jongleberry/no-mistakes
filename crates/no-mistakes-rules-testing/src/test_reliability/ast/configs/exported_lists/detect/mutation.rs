use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, CallExpression, Expression, Program, UnaryExpression, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashSet;

const CHANGING: [&str; 9] = [
    "push",
    "unshift",
    "splice",
    "pop",
    "shift",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
];

pub(super) fn mutates_any(program: &Program<'_>, names: &FxHashSet<&str>) -> bool {
    let mut gate = MutationGate {
        names,
        found: false,
    };
    gate.visit_program(program);
    gate.found
}

fn root_ident<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    let mut cur = unwrap_ts_wrappers(expr);
    while let Some(member) = cur.as_member_expression() {
        cur = unwrap_ts_wrappers(member.object());
    }
    match cur {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn root_member_ident<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    let cur = unwrap_ts_wrappers(expr);
    cur.as_member_expression()
        .and_then(|member| root_ident(member.object()))
}

struct MutationGate<'a, 'b> {
    names: &'a FxHashSet<&'b str>,
    found: bool,
}

impl<'a> Visit<'a> for MutationGate<'_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.found {
            return;
        }
        if let Some(member) = call.callee.as_member_expression() {
            if let Some(name) = member.static_property_name() {
                let mutating_call = name.as_str().is_some_and(|n| CHANGING.contains(&n))
                    && root_ident(member.object()).is_some_and(|id| self.names.contains(id));
                let object_assign = name.as_str() == Some("assign")
                    && matches!(unwrap_ts_wrappers(member.object()), Expression::Identifier(id) if id.name == "Object")
                    && call
                        .arguments
                        .first()
                        .and_then(|a| a.as_expression())
                        .and_then(root_ident)
                        .is_some_and(|id| self.names.contains(id));
                if mutating_call || object_assign {
                    self.found = true;
                    return;
                }
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if !self.found {
            if let Some(member) = expr.left.as_member_expression() {
                if root_ident(member.object()).is_some_and(|id| self.names.contains(id)) {
                    self.found = true;
                    return;
                }
            }
            walk::walk_assignment_expression(self, expr);
        }
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if !self.found {
            if let Some(member) = expr.argument.as_member_expression() {
                if root_ident(member.object()).is_some_and(|id| self.names.contains(id)) {
                    self.found = true;
                    return;
                }
            }
            walk::walk_update_expression(self, expr);
        }
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if !self.found {
            if expr.operator == UnaryOperator::Delete
                && root_member_ident(&expr.argument).is_some_and(|id| self.names.contains(id))
            {
                self.found = true;
                return;
            }
            walk::walk_unary_expression(self, expr);
        }
    }
}

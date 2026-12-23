use super::Lowerer;
use crate::navigation::ir::{Expr, ExprId, Text, UNKNOWN};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, IdentifierReference, SimpleAssignmentTarget,
    UpdateExpression,
};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::AssignmentOperator;

impl<'a> Lowerer<'_> {
    pub(super) fn assignment(&mut self, assignment: &AssignmentExpression<'a>) -> ExprId {
        let value = self.expression(&assignment.right);
        let value = match assignment.operator {
            AssignmentOperator::Assign
            | AssignmentOperator::LogicalOr
            | AssignmentOperator::LogicalAnd
            | AssignmentOperator::LogicalNullish => value,
            _ => UNKNOWN,
        };
        self.assign_target(&assignment.left, value);
        value
    }

    /// `count++` leaves a number the analysis does not compute.
    pub(super) fn update(&mut self, update: &UpdateExpression<'a>) -> ExprId {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(name) = &update.argument {
            self.write(name.name.as_str(), UNKNOWN);
        }
        UNKNOWN
    }

    pub(super) fn assign_target(&mut self, target: &AssignmentTarget<'a>, value: ExprId) {
        if let AssignmentTarget::AssignmentTargetIdentifier(identifier) = target {
            self.write(identifier.name.as_str(), value);
        } else if let Some(member) = target.as_member_expression() {
            let place = self.member(member);
            let (object, name) = match self.file.expressions[place as usize] {
                Expr::Member(object, name) => (object, name),
                Expr::Index(object, _) => (object, Text::ANY_MEMBER),
                _ => return,
            };
            self.member_writes.push((object, name, value));
            self.effect(Expr::Assign(object, name, value));
        } else {
            // A destructuring target or a cast: every name in it can change.
            let mut names = Names::default();
            names.visit_assignment_target(target);
            for name in names.0 {
                self.write(name, UNKNOWN);
            }
        }
    }
}

#[derive(Default)]
struct Names<'a>(Vec<&'a str>);

impl<'a> Visit<'a> for Names<'a> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.0.push(identifier.name.as_str());
    }
}

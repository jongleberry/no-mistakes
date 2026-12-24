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
        let logical = assignment.operator.to_logical_operator();
        let value = match assignment.operator {
            AssignmentOperator::Assign => value,
            _ if logical.is_some() => value,
            _ => UNKNOWN,
        };
        let member = self.assign_target(&assignment.left, value);
        let Some(operator) = logical else {
            return value;
        };
        // `path ||= '/home'` can also leave the value that was there.
        let place = match &assignment.left {
            AssignmentTarget::AssignmentTargetIdentifier(name) => self.read(name.name.as_str()),
            _ => member.unwrap_or(UNKNOWN),
        };
        self.push(Expr::Logical(operator, place, value))
    }

    /// `count++` leaves a number the analysis does not compute.
    pub(super) fn update(&mut self, update: &UpdateExpression<'a>) -> ExprId {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(name) = &update.argument {
            self.write(name.name.as_str(), UNKNOWN);
        }
        UNKNOWN
    }

    /// Returns the member this writes, if it is one.
    pub(super) fn assign_target(
        &mut self,
        target: &AssignmentTarget<'a>,
        value: ExprId,
    ) -> Option<ExprId> {
        if let AssignmentTarget::AssignmentTargetIdentifier(identifier) = target {
            self.write(identifier.name.as_str(), value);
        } else if let Some(member) = target.as_member_expression() {
            let place = self.member(member);
            let (object, name) = match self.file.expressions[place as usize] {
                Expr::Member(object, name) => (object, name),
                Expr::Index(object, _) => (object, Text::ANY_MEMBER),
                _ => return None,
            };
            self.member_writes.push((object, name, value));
            self.effect(Expr::Assign(object, name, value));
            return Some(place);
        } else {
            // A destructuring target or a cast: every name in it can change.
            let mut names = Names::default();
            names.visit_assignment_target(target);
            for name in names.0 {
                self.write(name, UNKNOWN);
            }
        }
        None
    }
}

#[derive(Default)]
struct Names<'a>(Vec<&'a str>);

impl<'a> Visit<'a> for Names<'a> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.0.push(identifier.name.as_str());
    }
}

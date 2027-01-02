//! A lazy write only reuses storage when the tested place survives the attempt.
use super::super::facts::{SymId, WriteKind};
use super::body::ExtractCtx;
use super::callee::{static_member_name, unwrap_expr};
use no_mistakes_ts_facts::syntax_helpers::statement_always_exits;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BinaryOperator, Expression, IdentifierReference,
    IfStatement, MemberExpression, UnaryOperator,
};
use oxc_ast_visit::Visit;

#[derive(PartialEq)]
pub(super) struct Place(oxc_semantic::SymbolId, Option<String>);

impl ExtractCtx<'_, '_> {
    pub(super) fn member_symbol(&self, target: &AssignmentTarget<'_>) -> Option<SymId> {
        self.assignment_place(target)
            .map(|place| place.0.index() as SymId)
    }

    fn symbol(&self, id: &IdentifierReference<'_>) -> Option<oxc_semantic::SymbolId> {
        self.scoping.get_reference(id.reference_id()).symbol_id()
    }

    fn member_place(&self, member: &MemberExpression<'_>) -> Option<Place> {
        let Expression::Identifier(id) = unwrap_expr(member.object()) else {
            return None;
        };
        Some(Place(self.symbol(id)?, Some(static_member_name(member)?)))
    }

    pub(super) fn assignment_place(&self, target: &AssignmentTarget<'_>) -> Option<Place> {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => Some(Place(self.symbol(id)?, None)),
            other => self.member_place(other.as_member_expression()?),
        }
    }

    fn nullish(&self, expr: &Expression<'_>) -> bool {
        match unwrap_expr(expr) {
            Expression::NullLiteral(_) => true,
            Expression::Identifier(id) => id.name == "undefined" && self.symbol(id).is_none(),
            _ => false,
        }
    }

    // Only the missing-value branch of a test on the exact same storage
    // can discharge a condition. Other paths may preserve an existing key.
    fn guard(&self, expr: &Expression<'_>, mut when_true: bool) -> Option<Place> {
        let mut tested = unwrap_expr(expr);
        while let Expression::UnaryExpression(unary) = tested {
            if unary.operator != UnaryOperator::LogicalNot {
                return None;
            }
            when_true = !when_true;
            tested = unwrap_expr(&unary.argument);
        }
        if let Expression::BinaryExpression(bin) = tested {
            let equality = match bin.operator {
                BinaryOperator::Equality | BinaryOperator::StrictEquality => true,
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => false,
                _ => return None,
            };
            // A missing property is undefined, which fails a strict null test.
            if matches!(
                bin.operator,
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
            ) && (matches!(unwrap_expr(&bin.left), Expression::NullLiteral(_))
                || matches!(unwrap_expr(&bin.right), Expression::NullLiteral(_)))
            {
                return None;
            }
            if equality != when_true {
                return None;
            }
            tested = if self.nullish(&bin.right) {
                unwrap_expr(&bin.left)
            } else if self.nullish(&bin.left) {
                unwrap_expr(&bin.right)
            } else {
                return None;
            };
        } else if when_true {
            return None;
        }
        match tested {
            Expression::Identifier(id) => Some(Place(self.symbol(id)?, None)),
            other => self.member_place(other.as_member_expression()?),
        }
    }

    pub(super) fn visit_branches(&mut self, branch: &IfStatement<'_>) {
        let prior = self.frame.guard.take();
        let depth = self.frame.conditional;
        let before = self.frame.exits;
        self.frame.conditional = depth + 1;
        self.frame.guard = self.guard(&branch.test, true);
        self.visit_statement(&branch.consequent);
        let middle = self.frame.exits;
        let alternate = branch.alternate.as_ref();
        if let Some(alt) = alternate {
            self.frame.conditional = depth + 1;
            self.frame.guard = self.guard(&branch.test, false);
            self.visit_statement(alt);
        }
        // Partial exits also guard the continuation, but only a complete
        // exit proves which side of the test reaches it.
        self.frame.conditional = depth + usize::from(self.frame.exits != before);
        self.frame.guard = if self.frame.exits == before {
            prior
        } else if self.frame.exits == middle && statement_always_exits(&branch.consequent) {
            self.guard(&branch.test, false)
        } else if middle == before && alternate.is_some_and(statement_always_exits) {
            self.guard(&branch.test, true)
        } else {
            None
        };
    }

    pub(super) fn assignment_kind(
        &self,
        target: &AssignmentTarget<'_>,
        op: AssignmentOperator,
    ) -> WriteKind {
        let depth = self.frame.conditional;
        let place = self.assignment_place(target);
        let lazy = matches!(
            op,
            AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr
        );
        let guarded = depth == 1 && place.is_some() && place == self.frame.guard;
        if (lazy && depth == 0) || (guarded && (lazy || op == AssignmentOperator::Assign)) {
            return place.map_or(WriteKind::Conditional, |p| {
                WriteKind::Lazy(p.0.index() as SymId)
            });
        }
        if self.frame.is_conditional() || op != AssignmentOperator::Assign {
            WriteKind::Conditional
        } else {
            WriteKind::Unconditional
        }
    }
}

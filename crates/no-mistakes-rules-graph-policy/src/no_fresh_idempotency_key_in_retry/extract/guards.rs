//! A lazy write only reuses storage when the tested place survives the attempt.
use super::super::facts::{SymId, WriteKind};
use super::body::ExtractCtx;
use super::callee::{static_member_name, unwrap_expr};
use oxc_ast::ast::{
    AssignmentTarget, BinaryOperator, Expression, IdentifierReference, MemberExpression,
    UnaryOperator,
};

#[derive(PartialEq)]
pub(super) struct Place(oxc_semantic::SymbolId, Option<String>);

impl ExtractCtx<'_, '_> {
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

    pub(super) fn guard(&self, expr: &Expression<'_>) -> Option<Place> {
        let tested = match unwrap_expr(expr) {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                &unary.argument
            }
            Expression::BinaryExpression(bin)
                if matches!(
                    bin.operator,
                    BinaryOperator::Equality | BinaryOperator::StrictEquality
                ) =>
            {
                if self.nullish(&bin.right) {
                    &bin.left
                } else if self.nullish(&bin.left) {
                    &bin.right
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        match unwrap_expr(tested) {
            Expression::Identifier(id) => Some(Place(self.symbol(id)?, None)),
            other => self.member_place(other.as_member_expression()?),
        }
    }

    pub(super) fn lazy_kind(&self, place: Option<&Place>) -> WriteKind {
        let Some(Place(sym, _)) = place else {
            return WriteKind::Conditional;
        };
        if self.is_captured(*sym) {
            return WriteKind::GuardedLazy;
        }
        WriteKind::Lazy(sym.index() as SymId)
    }

    pub(super) fn is_captured(&self, sym: oxc_semantic::SymbolId) -> bool {
        let declaring = self.scoping.symbol_scope_id(sym);
        self.frame.scope.is_some_and(|scope| {
            !self
                .scoping
                .scope_ancestors(declaring)
                .any(|ancestor| ancestor == scope)
        })
    }
}

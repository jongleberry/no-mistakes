//! A lazy write only reuses storage when the tested place survives the attempt.
use super::super::facts::{FnId, SymId, WriteKind};
use super::body::ExtractCtx;
use super::callee::{static_member_name, unwrap_expr};
use oxc_ast::ast::{
    AssignmentTarget, BinaryOperator, Expression, IdentifierReference, MemberExpression,
    ObjectPropertyKind, UnaryOperator,
};

#[derive(PartialEq)]
pub(super) struct Place(SymId, Option<String>);

pub(super) enum Initial {
    Empty,
    Object(Vec<String>),
    Captured,
    Other,
}

impl ExtractCtx<'_, '_> {
    fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymId> {
        self.scoping
            .get_reference(id.reference_id())
            .symbol_id()
            .map(|sym| sym.index() as SymId)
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

    pub(super) fn record_initial(&mut self, fn_id: FnId, symbol: SymId, init: &Expression<'_>) {
        let initial = match unwrap_expr(init) {
            expr if self.nullish(expr) => Initial::Empty,
            Expression::ObjectExpression(obj) => {
                let keys: Option<Vec<_>> = obj
                    .properties
                    .iter()
                    .map(|prop| {
                        let ObjectPropertyKind::ObjectProperty(pair) = prop else {
                            return None;
                        };
                        Some(pair.key.static_name()?.as_str()?.to_owned())
                    })
                    .collect();
                keys.map_or(Initial::Other, Initial::Object)
            }
            Expression::Identifier(id)
                if self
                    .symbol(id)
                    .is_some_and(|sym| !self.facts.functions[fn_id].locals.contains_key(&sym)) =>
            {
                Initial::Captured
            }
            _ => Initial::Other,
        };
        self.initial.insert(symbol, initial);
    }

    pub(super) fn lazy_kind(&self, fn_id: FnId, place: Option<&Place>) -> WriteKind {
        let Some(Place(sym, field)) = place else {
            return WriteKind::Conditional;
        };
        let func = &self.facts.functions[fn_id];
        if !func.locals.contains_key(sym) {
            return WriteKind::GuardedLazy;
        }
        if func.outer_writes.iter().any(|write| write.symbol == *sym) {
            return WriteKind::Conditional;
        }
        match (self.initial.get(sym), field) {
            (None | Some(Initial::Empty), None) => WriteKind::Unconditional,
            (Some(Initial::Object(keys)), Some(name)) if !keys.contains(name) => {
                WriteKind::Unconditional
            }
            (Some(Initial::Captured), Some(_)) => WriteKind::GuardedLazy,
            _ => WriteKind::Conditional,
        }
    }
}

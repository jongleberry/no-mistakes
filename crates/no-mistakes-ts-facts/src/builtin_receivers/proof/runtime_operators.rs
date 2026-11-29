use super::{Evidence, Names, ValueKind};
use oxc_ast::ast::*;

impl Names {
    pub(super) fn runtime_unary(
        &self,
        unary: &UnaryExpression<'_>,
        depth: u8,
    ) -> Option<ValueKind> {
        match unary.operator {
            UnaryOperator::UnaryPlus => Some(ValueKind::Number),
            UnaryOperator::LogicalNot | UnaryOperator::Delete => Some(ValueKind::Boolean),
            UnaryOperator::Typeof => Some(ValueKind::String),
            UnaryOperator::UnaryNegation | UnaryOperator::BitwiseNot => self
                .value_kind_with_evidence(&unary.argument, depth, Evidence::Runtime)
                .filter(|kind| matches!(kind, ValueKind::Number | ValueKind::BigInt)),
            UnaryOperator::Void => None,
        }
    }

    pub(super) fn runtime_binary(
        &self,
        binary: &BinaryExpression<'_>,
        depth: u8,
    ) -> Option<ValueKind> {
        if !binary.operator.is_arithmetic() {
            return None;
        }
        let left = self.value_kind_with_evidence(&binary.left, depth, Evidence::Runtime);
        let right = self.value_kind_with_evidence(&binary.right, depth, Evidence::Runtime);
        if binary.operator == BinaryOperator::Addition
            && [left, right].contains(&Some(ValueKind::String))
        {
            return Some(ValueKind::String);
        }
        left.filter(|kind| matches!(kind, ValueKind::Number | ValueKind::BigInt) && left == right)
    }
}

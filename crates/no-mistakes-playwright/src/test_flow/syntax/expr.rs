use super::{record::literal, Syntax};
use crate::test_flow::{BinaryOp, LogicalOp, LowerError, Value};
use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, ChainElement, ChainExpression, ComputedMemberExpression,
    ConditionalExpression, Expression, LogicalOperator, UnaryExpression, UnaryOperator,
};

impl Syntax<'_, '_> {
    pub(super) fn lower_extended(
        &self,
        expr: &Expression<'_>,
    ) -> Option<Result<Value, LowerError>> {
        match expr {
            Expression::ComputedMemberExpression(member) if !member.optional => {
                Some(self.lower_computed(member))
            }
            Expression::ChainExpression(chain) => Some(self.lower_chain(chain)),
            Expression::LogicalExpression(choice) => Some(self.lower_logical(expr, choice)),
            Expression::ConditionalExpression(cond) => Some(self.lower_conditional(cond)),
            Expression::BinaryExpression(bin) => Some(self.lower_binary(expr, bin)),
            Expression::UnaryExpression(unary) => Some(self.lower_unary(expr, unary)),
            _ => None,
        }
    }

    fn lower_computed(&self, member: &ComputedMemberExpression<'_>) -> Result<Value, LowerError> {
        if let Some(rest) = self.rest_item(member) {
            return Ok(rest);
        }
        Ok(Value::ComputedMember(
            Box::new(self.value(&member.object)?),
            Box::new(self.value(&member.expression)?),
        ))
    }

    pub(super) fn lower_chain(&self, chain: &ChainExpression<'_>) -> Result<Value, LowerError> {
        if let Some(status) = self.navigation_status(chain) {
            return Ok(status);
        }
        self.optional_element(&chain.expression).ok_or_else(|| {
            self.err(
                chain.span.start,
                "could not lower an optional chaining expression",
            )
        })
    }

    fn optional_element(&self, element: &ChainElement<'_>) -> Option<Value> {
        let ChainElement::StaticMemberExpression(member) = element else {
            return None;
        };
        let owner = self.optional_object(&member.object)?;
        Some(Value::OptionalMember(
            Box::new(owner),
            member.property.name.to_string(),
        ))
    }

    fn optional_object(&self, expr: &Expression<'_>) -> Option<Value> {
        match expr.get_inner_expression() {
            Expression::ChainExpression(inner) => self.optional_element(&inner.expression),
            Expression::StaticMemberExpression(member) => {
                let owner = self.optional_object(&member.object)?;
                Some(Value::OptionalMember(
                    Box::new(owner),
                    member.property.name.to_string(),
                ))
            }
            other => self.value(other).ok(),
        }
    }

    pub(super) fn lower_logical(
        &self,
        expr: &Expression<'_>,
        choice: &oxc_ast::ast::LogicalExpression<'_>,
    ) -> Result<Value, LowerError> {
        if let Some(fallback) = self.fallback(expr) {
            return Ok(fallback);
        }
        let op = match choice.operator {
            LogicalOperator::And => LogicalOp::And,
            LogicalOperator::Or => LogicalOp::Or,
            LogicalOperator::Coalesce => LogicalOp::Coalesce,
        };
        Ok(Value::Logical {
            op,
            left: Box::new(self.value(&choice.left)?),
            right: Box::new(self.value(&choice.right)?),
        })
    }

    pub(super) fn lower_conditional(
        &self,
        cond: &ConditionalExpression<'_>,
    ) -> Result<Value, LowerError> {
        Ok(Value::Conditional {
            test: Box::new(self.value(&cond.test)?),
            consequent: Box::new(self.value(&cond.consequent)?),
            alternate: Box::new(self.value(&cond.alternate)?),
        })
    }

    pub(super) fn lower_binary(
        &self,
        expr: &Expression<'_>,
        bin: &BinaryExpression<'_>,
    ) -> Result<Value, LowerError> {
        let op = match bin.operator {
            BinaryOperator::StrictEquality => BinaryOp::StrictEq,
            BinaryOperator::StrictInequality => BinaryOp::StrictNeq,
            BinaryOperator::Addition => BinaryOp::Add,
            BinaryOperator::Subtraction
            | BinaryOperator::Multiplication
            | BinaryOperator::Division
            | BinaryOperator::Remainder
            | BinaryOperator::LessThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterEqualThan
            | BinaryOperator::Equality
            | BinaryOperator::Inequality => BinaryOp::Coercing,
            _ => return Err(self.lower_err_for_expr(expr)),
        };
        Ok(Value::Binary {
            op,
            left: Box::new(self.value(&bin.left)?),
            right: Box::new(self.value(&bin.right)?),
        })
    }

    pub(super) fn lower_unary(
        &self,
        expr: &Expression<'_>,
        unary: &UnaryExpression<'_>,
    ) -> Result<Value, LowerError> {
        if let Some(lit) = literal(expr) {
            return Ok(lit);
        }
        let negate = match unary.operator {
            UnaryOperator::LogicalNot => true,
            UnaryOperator::Typeof => false,
            _ => return Err(self.lower_err_for_expr(expr)),
        };
        Ok(Value::PureUnary {
            negate,
            argument: Box::new(self.value(&unary.argument)?),
        })
    }
}

use super::super::expr_ops::{
    eval_binary_value, eval_unary_value, impl_expr_value, merge_branch, ExprValue,
};
use super::expr::is_pending_or_awaited_callback;
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::{BinaryOp, LogicalOp, Value};

impl_expr_value!(NavValue<'_>);

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_extended(
        &mut self,
        frame: &NavFrame<'a>,
        value: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        match value {
            Value::PureUnary { negate, argument } => {
                self.eval_pure_unary(frame, *negate, argument, line)
            }
            Value::Binary { op, left, right } => self.eval_binary_op(frame, *op, left, right, line),
            Value::Conditional {
                test,
                consequent,
                alternate,
            } => self.eval_conditional(frame, (test, consequent, alternate), line),
            Value::Logical { op, left, right } => self.eval_logical(frame, *op, left, right, line),
            Value::ComputedMember(owner, key) => self.eval_computed(frame, owner, key, line),
            Value::OptionalChain(base, hops) => self.eval_optional_chain(frame, base, hops, line),
            _ => Ok((
                crate::test_flow::evaluate::helpers::HelperValue::literal(value),
                NavCount::Exact(0),
            )),
        }
    }

    fn eval_pure_unary(
        &mut self,
        frame: &NavFrame<'a>,
        negate: bool,
        argument: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (val, nav) = self.eval_value(frame, argument, line)?;
        if is_pending_or_awaited_callback(&val) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((eval_unary_value(negate, &val), nav))
    }

    fn eval_binary_op(
        &mut self,
        frame: &NavFrame<'a>,
        op: BinaryOp,
        left: &Value,
        right: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (lv, ln) = self.eval_value(frame, left, line)?;
        let rhs = frame.may_not_run();
        let (rv, rn) = self.eval_value(&rhs, right, line)?;
        if is_pending_or_awaited_callback(&lv) || is_pending_or_awaited_callback(&rv) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((eval_binary_value(op, &lv, &rv)?, ln.add(rn)))
    }

    fn eval_conditional(
        &mut self,
        frame: &NavFrame<'a>,
        (test, consequent, alternate): (&Value, &Value, &Value),
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (tv, tn) = self.eval_value(frame, test, line)?;
        if is_pending_or_awaited_callback(&tv) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        let arm = frame.may_not_run();
        let (lv, ln) = self.eval_value(&arm, consequent, line)?;
        let (rv, rn) = self.eval_value(&arm, alternate, line)?;
        Ok((merge_branch(lv, rv)?, tn.add(ln.max(rn))))
    }

    fn eval_logical(
        &mut self,
        frame: &NavFrame<'a>,
        op: LogicalOp,
        left: &Value,
        right: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (lv, ln) = self.eval_value(frame, left, line)?;
        if is_pending_or_awaited_callback(&lv) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        let rhs = frame.may_not_run();
        let (rv, rn) = self.eval_value(&rhs, right, line)?;
        let nav = ln.add(NavCount::Exact(0).max(rn));
        if op == LogicalOp::Coalesce && matches!(lv, NavValue::Absent) && rv.is_plain_branch() {
            return Ok((rv, nav));
        }
        Ok((merge_branch(lv, rv)?, nav))
    }
}

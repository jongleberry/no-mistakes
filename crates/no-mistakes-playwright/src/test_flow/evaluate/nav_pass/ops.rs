use super::super::expr_ops::{eval_binary, merge_prim, BinResult, Prim, COND_VALUE};
use super::super::helpers::HelperValue;
use super::expr::is_pending_or_awaited_callback;
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::{BinaryOp, CallbackKind, LogicalOp, Value};

pub(super) fn as_prim(value: &NavValue<'_>) -> Option<Prim> {
    match value {
        NavValue::Text(text) => Some(Prim::Text(text.clone())),
        NavValue::Number(num) => Some(Prim::Number(*num)),
        NavValue::Boolean(b) => Some(Prim::Boolean(*b)),
        NavValue::Absent => Some(Prim::Absent),
        _ => None,
    }
}

fn from_prim<'a>(prim: Prim) -> NavValue<'a> {
    match prim {
        Prim::Text(text) => NavValue::Text(text),
        Prim::Number(num) => NavValue::Number(num),
        Prim::Boolean(b) => NavValue::Boolean(b),
        Prim::Absent => NavValue::Absent,
    }
}

fn is_plain_branch_value(value: &NavValue<'_>) -> bool {
    matches!(
        value,
        NavValue::Other
            | NavValue::Absent
            | NavValue::Text(_)
            | NavValue::Number(_)
            | NavValue::Boolean(_)
            | NavValue::Callback(CallbackKind::Safe)
    )
}

fn merge_branch<'a>(l: NavValue<'a>, r: NavValue<'a>) -> Result<NavValue<'a>, &'static str> {
    if !is_plain_branch_value(&l) || !is_plain_branch_value(&r) {
        return Err(COND_VALUE);
    }
    if let (Some(lp), Some(rp)) = (as_prim(&l), as_prim(&r)) {
        return Ok(merge_prim(lp, rp).map_or(NavValue::Other, from_prim));
    }
    Ok(NavValue::Other)
}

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
            Value::OptionalMember(owner, name) => self.eval_optional(frame, owner, name, line),
            _ => Ok((NavValue::literal(value), NavCount::Exact(0))),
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
        let out = match (negate, val) {
            (true, NavValue::Boolean(b)) => NavValue::Boolean(!b),
            _ => NavValue::Other,
        };
        Ok((out, nav))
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
        let (rv, rn) = self.eval_value(frame, right, line)?;
        if is_pending_or_awaited_callback(&lv) || is_pending_or_awaited_callback(&rv) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        let out = match eval_binary(op, as_prim(&lv), as_prim(&rv))? {
            BinResult::Text(text) => NavValue::Text(text),
            BinResult::Boolean(b) => NavValue::Boolean(b),
            BinResult::Other => NavValue::Other,
        };
        Ok((out, ln.add(rn)))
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
        let (lv, ln) = self.eval_value(frame, consequent, line)?;
        let (rv, rn) = self.eval_value(frame, alternate, line)?;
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
        let (rv, rn) = self.eval_value(frame, right, line)?;
        let nav = ln.add(NavCount::Exact(0).max(rn));
        if op == LogicalOp::Coalesce && matches!(lv, NavValue::Absent) && is_plain_branch_value(&rv)
        {
            return Ok((rv, nav));
        }
        Ok((merge_branch(lv, rv)?, nav))
    }
}

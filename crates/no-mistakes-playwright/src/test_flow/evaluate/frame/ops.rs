use super::super::calls::is_pending_or_awaited_callback;
use super::super::expr_ops::{
    eval_binary, merge_prim, BinResult, Prim, COND_ACTION, COND_EFFECT, COND_VALUE, LOGICAL_EFFECT,
};
use super::super::helpers::HelperValue;
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::{BinaryOp, CallbackKind, LogicalOp, Value};

pub(super) fn as_prim(value: &Runtime<'_>) -> Option<Prim> {
    match value {
        Runtime::Text(text) => Some(Prim::Text(text.clone())),
        Runtime::Number(num) => Some(Prim::Number(*num)),
        Runtime::Boolean(b) => Some(Prim::Boolean(*b)),
        Runtime::Absent => Some(Prim::Absent),
        _ => None,
    }
}

fn from_prim<'a>(prim: Prim) -> Runtime<'a> {
    match prim {
        Prim::Text(text) => Runtime::Text(text),
        Prim::Number(num) => Runtime::Number(num),
        Prim::Boolean(b) => Runtime::Boolean(b),
        Prim::Absent => Runtime::Absent,
    }
}

fn is_plain_branch_value(value: &Runtime<'_>) -> bool {
    matches!(
        value,
        Runtime::Other
            | Runtime::Absent
            | Runtime::Text(_)
            | Runtime::Number(_)
            | Runtime::Boolean(_)
            | Runtime::Options {
                callback: CallbackKind::Safe,
                ..
            }
            | Runtime::Callback(CallbackKind::Safe)
    )
}

fn merge_branch<'a>(left: Runtime<'a>, right: Runtime<'a>) -> Result<Runtime<'a>, &'static str> {
    if !is_plain_branch_value(&left) || !is_plain_branch_value(&right) {
        return Err(COND_VALUE);
    }
    if let (Some(lp), Some(rp)) = (as_prim(&left), as_prim(&right)) {
        return Ok(merge_prim(lp, rp).map_or(Runtime::Other, from_prim));
    }
    if let (Runtime::Options { trial: t1, .. }, Runtime::Options { trial: t2, .. }) =
        (&left, &right)
    {
        return Ok(Runtime::Options {
            trial: (t1 == t2).then_some(*t1).flatten(),
            callback: CallbackKind::Safe,
        });
    }
    Ok(Runtime::Other)
}

fn effects_changed(before: &Effects, after: &Effects) -> Option<&'static str> {
    if after.navigations != before.navigations
        || after.confirmations != before.confirmations
        || after.pending != before.pending
        || after.unchecked.len() != before.unchecked.len()
        || after.deferred_failure.is_some() && before.deferred_failure.is_none()
        || after.uncertain_action.is_some() && before.uncertain_action.is_none()
    {
        return Some(COND_EFFECT);
    }
    (after.acts && !before.acts).then_some(COND_ACTION)
}

impl<'a> Frame<'a> {
    pub(super) fn eval_extended(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        match value {
            Value::PureUnary { negate, argument } => {
                self.eval_pure_unary(*negate, argument, line, modules, effects)
            }
            Value::Binary { op, left, right } => {
                self.eval_binary_op(*op, left, right, line, modules, effects)
            }
            Value::Conditional {
                test,
                consequent,
                alternate,
            } => self.eval_conditional((test, consequent, alternate), line, modules, effects),
            Value::Logical { op, left, right } => {
                self.eval_logical(*op, left, right, line, modules, effects)
            }
            Value::ComputedMember(owner, key) => {
                self.eval_computed(owner, key, line, modules, effects)
            }
            Value::OptionalMember(owner, name) => {
                self.eval_optional(owner, name, line, modules, effects)
            }
            _ => Ok(Runtime::literal(value)),
        }
    }

    fn eval_pure_unary(
        &self,
        negate: bool,
        argument: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let val = self.value(argument, line, modules, effects)?;
        if is_pending_or_awaited_callback(&val) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(match (negate, val) {
            (true, Runtime::Boolean(b)) => Runtime::Boolean(!b),
            _ => Runtime::Other,
        })
    }

    fn eval_binary_op(
        &self,
        op: BinaryOp,
        left: &Value,
        right: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let lv = self.value(left, line, modules, effects)?;
        let rv = self.value(right, line, modules, effects)?;
        if is_pending_or_awaited_callback(&lv) || is_pending_or_awaited_callback(&rv) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(match eval_binary(op, as_prim(&lv), as_prim(&rv))? {
            BinResult::Text(text) => Runtime::Text(text),
            BinResult::Boolean(b) => Runtime::Boolean(b),
            BinResult::Other => Runtime::Other,
        })
    }

    fn eval_conditional(
        &self,
        (test, consequent, alternate): (&Value, &Value, &Value),
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let tv = self.value(test, line, modules, effects)?;
        if is_pending_or_awaited_callback(&tv) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        let mut then_fx = effects.clone();
        let then_val = self.value(consequent, line, modules, &mut then_fx)?;
        if let Some(err) = effects_changed(effects, &then_fx) {
            return Err(err);
        }
        let mut else_fx = effects.clone();
        let else_val = self.value(alternate, line, modules, &mut else_fx)?;
        if let Some(err) = effects_changed(effects, &else_fx) {
            return Err(err);
        }
        merge_branch(then_val, else_val)
    }

    fn eval_logical(
        &self,
        op: LogicalOp,
        left: &Value,
        right: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let lv = self.value(left, line, modules, effects)?;
        if is_pending_or_awaited_callback(&lv) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        let mut right_fx = effects.clone();
        let rv = self.value(right, line, modules, &mut right_fx)?;
        if effects_changed(effects, &right_fx).is_some() {
            return Err(LOGICAL_EFFECT);
        }
        if op == LogicalOp::Coalesce && matches!(lv, Runtime::Absent) && is_plain_branch_value(&rv)
        {
            return Ok(rv);
        }
        merge_branch(lv, rv)
    }
}

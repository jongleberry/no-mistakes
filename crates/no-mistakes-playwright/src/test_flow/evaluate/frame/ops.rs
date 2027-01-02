use super::super::calls::is_pending_or_awaited_callback;
use super::super::expr_ops::{
    eval_binary_value, eval_unary_value, impl_expr_value, merge_branch, ExprValue, COND_ACTION,
    COND_EFFECT, LOGICAL_EFFECT,
};
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::{BinaryOp, CallbackKind, LogicalOp, Value};

impl_expr_value!(
    Runtime<'_>,
    extra: Runtime::Options { callback: CallbackKind::Safe, .. },
    merge: |left: &Runtime<'_>, right: &Runtime<'_>| match (left, right) {
        (Runtime::Options { trial: t1, .. }, Runtime::Options { trial: t2, .. }) => {
            Some(Runtime::Options {
                trial: (t1 == t2).then_some(*t1).flatten(),
                callback: CallbackKind::Safe,
            })
        }
        _ => None,
    }
);

pub(super) fn effects_changed(before: &Effects, after: &Effects) -> Option<&'static str> {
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
            Value::OptionalChain(base, hops) => {
                self.eval_optional_chain(base, hops, line, modules, effects)
            }
            _ => Ok(crate::test_flow::evaluate::helpers::HelperValue::literal(
                value,
            )),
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
        Ok(eval_unary_value(negate, &val))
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
        eval_binary_value(op, &lv, &rv)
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
        let arm = self.may_not_run();
        let mut then_fx = effects.clone();
        let then_val = arm.value(consequent, line, modules, &mut then_fx)?;
        if let Some(err) = effects_changed(effects, &then_fx) {
            return Err(err);
        }
        let mut else_fx = effects.clone();
        let else_val = arm.value(alternate, line, modules, &mut else_fx)?;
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
        let rhs = self.may_not_run();
        let mut right_fx = effects.clone();
        let rv = rhs.value(right, line, modules, &mut right_fx)?;
        if effects_changed(effects, &right_fx).is_some() {
            return Err(LOGICAL_EFFECT);
        }
        if op == LogicalOp::Coalesce && matches!(lv, Runtime::Absent) && rv.is_plain_branch() {
            return Ok(rv);
        }
        merge_branch(lv, rv)
    }
}

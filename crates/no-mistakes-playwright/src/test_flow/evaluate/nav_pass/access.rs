use super::super::expr_ops::{
    eval_chain_computed_value, Execution, ExprValue, COMPUTED_ERR, KEY_HOOK, OPTIONAL_CONTAINER,
    OPTIONAL_ERR,
};
use super::super::helpers::{eval_record, is_object_proto_key};
use super::expr::{carries_fixture, is_pending_or_awaited_callback};
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::{ChainHop, Value};

impl<'a> NavPass<'a, '_, '_> {
    fn eval_record_base(
        &mut self,
        frame: &NavFrame<'a>,
        owner: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (ov, mut on) = self.eval_value(frame, owner, line)?;
        let ov = match (owner, &ov) {
            (Value::Container(c), _) if c.record.is_some() && !carries_fixture(&ov) => {
                eval_record(c.record.as_deref().unwrap_or(&[]), ov, &mut |f| {
                    let (v, n) = self.eval_value(frame, f, line)?;
                    on = on.add(n);
                    Ok(v)
                })?
            }
            _ => ov,
        };
        Ok((ov, on))
    }

    pub(super) fn eval_computed(
        &mut self,
        frame: &NavFrame<'a>,
        owner: &Value,
        key: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (ov, on) = self.eval_record_base(frame, owner, line)?;
        let (kv, kn) = self.eval_value(frame, key, line)?;
        if is_pending_or_awaited_callback(&ov) || is_pending_or_awaited_callback(&kv) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        let kp = kv.as_prim().ok_or(KEY_HOOK)?;
        let out = match ov {
            NavValue::Record(rec) if !rec.is_escaped() && !rec.any(carries_fixture) => rec
                .get(&kp.key_string().ok_or(KEY_HOOK)?)
                .ok_or(COMPUTED_ERR)?,
            _ => return Err(COMPUTED_ERR),
        };
        Ok((out, on.add(kn)))
    }

    pub(super) fn eval_optional_chain(
        &mut self,
        frame: &NavFrame<'a>,
        base: &Value,
        hops: &[ChainHop],
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (mut current, mut nav) = self.eval_record_base(frame, base, line)?;
        for hop in hops {
            if is_pending_or_awaited_callback(&current) {
                return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
            }
            if hop.is_optional() && matches!(current, NavValue::Absent) {
                return Ok((NavValue::Absent, nav));
            }
            current = match hop {
                ChainHop::Static { name, .. } => {
                    self.eval_chain_static(current, name, frame.execution)?
                }
                ChainHop::Computed { key, optional } => {
                    let (next, kn) =
                        self.eval_chain_computed(frame, current, key, *optional, line)?;
                    nav = nav.add(kn);
                    next
                }
            };
        }
        Ok((current, nav))
    }

    fn eval_chain_static(
        &self,
        ov: NavValue<'a>,
        name: &str,
        execution: Execution,
    ) -> Result<NavValue<'a>, &'static str> {
        match ov {
            NavValue::Absent => execution.on_absent_member(),
            NavValue::Record(rec) if rec.any(carries_fixture) => Err(OPTIONAL_CONTAINER),
            NavValue::Record(rec) if rec.is_escaped() => Ok(NavValue::Other),
            NavValue::Record(rec) => Ok(rec.get(name).unwrap_or(if is_object_proto_key(name) {
                NavValue::Other
            } else {
                NavValue::Absent
            })),
            NavValue::Other | NavValue::Text(_) | NavValue::Number(_) | NavValue::Boolean(_) => {
                Ok(NavValue::Other)
            }
            _ => Err(OPTIONAL_ERR),
        }
    }

    fn eval_chain_computed(
        &mut self,
        frame: &NavFrame<'a>,
        ov: NavValue<'a>,
        key: &Value,
        optional: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (kv, kn) = self.eval_value(frame, key, line)?;
        if kn != NavCount::Exact(0) {
            return Err(OPTIONAL_ERR);
        }
        if is_pending_or_awaited_callback(&kv) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((
            eval_chain_computed_value(&ov, &kv, optional, frame.execution)?,
            kn,
        ))
    }
}

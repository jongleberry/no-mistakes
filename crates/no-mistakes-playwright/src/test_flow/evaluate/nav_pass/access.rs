use super::super::expr_ops::{ExprValue, COMPUTED_ERR, KEY_HOOK, OPTIONAL_CONTAINER, OPTIONAL_ERR};
use super::super::helpers::{eval_record, is_object_proto_key};
use super::expr::{carries_fixture, is_pending_or_awaited_callback};
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::Value;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_computed(
        &mut self,
        frame: &NavFrame<'a>,
        owner: &Value,
        key: &Value,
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

    pub(super) fn eval_optional(
        &mut self,
        frame: &NavFrame<'a>,
        owner: &Value,
        name: &str,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (ov, nav) = self.eval_value(frame, owner, line)?;
        if is_pending_or_awaited_callback(&ov) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        let out = match ov {
            NavValue::Absent => NavValue::Absent,
            NavValue::Record(rec) if rec.any(carries_fixture) => return Err(OPTIONAL_CONTAINER),
            NavValue::Record(rec) if rec.is_escaped() => NavValue::Other,
            NavValue::Record(rec) => rec.get(name).unwrap_or(if is_object_proto_key(name) {
                NavValue::Other
            } else {
                NavValue::Absent
            }),
            NavValue::Other | NavValue::Text(_) | NavValue::Number(_) | NavValue::Boolean(_) => {
                NavValue::Other
            }
            _ => return Err(OPTIONAL_ERR),
        };
        Ok((out, nav))
    }
}

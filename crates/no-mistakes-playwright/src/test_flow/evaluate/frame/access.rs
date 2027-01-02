use super::super::calls::{carries_fixture, is_pending_or_awaited_callback};
use super::super::expr_ops::{ExprValue, COMPUTED_ERR, KEY_HOOK, OPTIONAL_CONTAINER, OPTIONAL_ERR};
use super::super::helpers::{eval_record, is_object_proto_key};
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::{CallbackKind, Value};

impl<'a> Frame<'a> {
    pub(super) fn eval_computed(
        &self,
        owner: &Value,
        key: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let ov = self.value(owner, line, modules, effects)?;
        let ov = match (owner, &ov) {
            (Value::Container(c), _) if c.record.is_some() && !carries_fixture(&ov) => {
                eval_record(c.record.as_deref().unwrap_or(&[]), ov, &mut |f| {
                    self.value(f, line, modules, effects)
                })?
            }
            _ => ov,
        };
        let kv = self.value(key, line, modules, effects)?;
        if is_pending_or_awaited_callback(&ov) || is_pending_or_awaited_callback(&kv) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        let kp = kv.as_prim().ok_or(KEY_HOOK)?;
        match ov {
            Runtime::Record(rec) if !rec.is_escaped() && !rec.any(carries_fixture) => {
                let name = kp.key_string().ok_or(KEY_HOOK)?;
                rec.get(&name).ok_or(COMPUTED_ERR)
            }
            _ => Err(COMPUTED_ERR),
        }
    }

    pub(super) fn eval_optional(
        &self,
        owner: &Value,
        name: &str,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let ov = self.value(owner, line, modules, effects)?;
        if is_pending_or_awaited_callback(&ov) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        match ov {
            Runtime::Absent => Ok(Runtime::Absent),
            Runtime::Record(rec) => {
                if rec.any(carries_fixture) {
                    return Err(OPTIONAL_CONTAINER);
                }
                Ok(if rec.is_escaped() {
                    Runtime::Other
                } else {
                    rec.get(name).unwrap_or(if is_object_proto_key(name) {
                        Runtime::Other
                    } else {
                        Runtime::Absent
                    })
                })
            }
            Runtime::Other
            | Runtime::Text(_)
            | Runtime::Number(_)
            | Runtime::Boolean(_)
            | Runtime::Options {
                callback: CallbackKind::Safe,
                ..
            } => Ok(Runtime::Other),
            _ => Err(OPTIONAL_ERR),
        }
    }
}

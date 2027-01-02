use super::super::calls::{carries_fixture, is_pending_or_awaited_callback};
use super::super::expr_ops::{
    eval_chain_computed_value, ExprValue, COMPUTED_ERR, KEY_HOOK, OPTIONAL_CONTAINER, OPTIONAL_ERR,
};
use super::super::helpers::{eval_record, is_object_proto_key};
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::{CallbackKind, ChainHop, Value};

impl<'a> Frame<'a> {
    fn eval_record_base(
        &self,
        owner: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let ov = self.value(owner, line, modules, effects)?;
        match (owner, &ov) {
            (Value::Container(c), _) if c.record.is_some() && !carries_fixture(&ov) => {
                eval_record(c.record.as_deref().unwrap_or(&[]), ov, &mut |f| {
                    self.value(f, line, modules, effects)
                })
            }
            _ => Ok(ov),
        }
    }

    pub(super) fn eval_computed(
        &self,
        owner: &Value,
        key: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let ov = self.eval_record_base(owner, line, modules, effects)?;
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

    pub(super) fn eval_optional_chain(
        &self,
        base: &Value,
        hops: &[ChainHop],
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let mut current = self.eval_record_base(base, line, modules, effects)?;
        for hop in hops {
            if is_pending_or_awaited_callback(&current) {
                return Err(super::super::handles::INLINE_CALLBACK);
            }
            if hop.is_optional() && matches!(current, Runtime::Absent) {
                return Ok(Runtime::Absent);
            }
            current = match hop {
                ChainHop::Static { name, .. } => self.eval_chain_static(current, name)?,
                ChainHop::Computed { key, optional } => {
                    self.eval_chain_computed(current, key, *optional, line, modules, effects)?
                }
            };
        }
        Ok(current)
    }

    fn eval_chain_static(&self, ov: Runtime<'a>, name: &str) -> Result<Runtime<'a>, &'static str> {
        match ov {
            Runtime::Absent => self.execution.on_absent_member(),
            Runtime::Record(rec) if rec.any(carries_fixture) => Err(OPTIONAL_CONTAINER),
            Runtime::Record(rec) if rec.is_escaped() => Ok(Runtime::Other),
            Runtime::Record(rec) => Ok(rec.get(name).unwrap_or(if is_object_proto_key(name) {
                Runtime::Other
            } else {
                Runtime::Absent
            })),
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

    fn eval_chain_computed(
        &self,
        ov: Runtime<'a>,
        key: &Value,
        optional: bool,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let mut key_fx = effects.clone();
        let kv = self.value(key, line, modules, &mut key_fx)?;
        if super::ops::effects_changed(effects, &key_fx).is_some() {
            return Err(OPTIONAL_ERR);
        }
        if is_pending_or_awaited_callback(&kv) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        *effects = key_fx;
        eval_chain_computed_value(&ov, &kv, optional, self.execution)
    }
}

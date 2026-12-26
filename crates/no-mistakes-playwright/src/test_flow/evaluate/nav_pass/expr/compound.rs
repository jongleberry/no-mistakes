use super::{callback_kind, is_pending_or_awaited_callback};
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::handles::INLINE_CALLBACK;
use crate::test_flow::{
    CallbackKind, CallbackParamUse, ContainerFacts, ContainerReferences, Value,
};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_container(
        &mut self,
        frame: &NavFrame<'a>,
        container: &ContainerFacts,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        frame.check_container_operations(container)?;
        if let Some(elements) = &container.elements {
            let (values, nav) = self.eval_args(frame, elements, line)?;
            return Ok((NavValue::Sequence(values.into()), nav));
        }
        let tracked = frame.references_tracked(&container.references);
        let val = if tracked || container.getter_may_act(&frame.bindings) {
            NavValue::ContainerWithFixture {
                getter_only: !tracked,
            }
        } else {
            match frame.references_callback_kind(&container.references) {
                CallbackKind::Safe => NavValue::Other,
                kind => NavValue::CallbackContainer(kind),
            }
        };
        Ok((val, NavCount::Exact(0)))
    }

    pub(in super::super) fn eval_callback(
        &self,
        frame: &NavFrame<'a>,
        references: &ContainerReferences,
        param_use: CallbackParamUse,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let captures = frame.references_callback_kind(references);
        if param_use.unawaited
            || (param_use.is_async && captures != CallbackKind::Safe)
            || frame.references_fixture(references)
        {
            return Err(INLINE_CALLBACK);
        }
        Ok((
            NavValue::Callback(param_use.kind.max(captures)),
            NavCount::Exact(0),
        ))
    }

    pub(super) fn eval_promise_all(
        &mut self,
        frame: &NavFrame<'a>,
        elements: &[Value],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (values, nav) = self.eval_args(frame, elements, line)?;
        if awaited && values.iter().any(is_pending_or_awaited_callback) {
            return Err(INLINE_CALLBACK);
        }
        if !awaited
            && values
                .iter()
                .any(|v| callback_kind(v) >= CallbackKind::PendingOp)
        {
            return Ok((NavValue::PendingCallback, nav));
        }
        let value = if awaited {
            NavValue::Sequence(values.into())
        } else {
            NavValue::Other
        };
        Ok((value, nav))
    }

    pub(super) fn eval_await(
        &mut self,
        frame: &NavFrame<'a>,
        inner: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (value, nav) = self.eval_value(frame, inner, line)?;
        if is_pending_or_awaited_callback(&value) {
            return Err(INLINE_CALLBACK);
        }
        Ok((value, nav))
    }
}

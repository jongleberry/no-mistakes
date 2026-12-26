use super::is_pending_or_awaited_callback;
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::handles::INLINE_CALLBACK;
use crate::test_flow::{CallbackParamUse, ContainerFacts, ContainerReferences, Value};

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
        let val = if frame.references_tracked(&container.references) {
            NavValue::ContainerWithFixture
        } else if frame.references_awaited_callback(&container.references) {
            NavValue::CallbackContainer
        } else {
            NavValue::Other
        };
        Ok((val, NavCount::Exact(0)))
    }

    pub(super) fn eval_callback(
        &self,
        frame: &NavFrame<'a>,
        references: &ContainerReferences,
        param_use: CallbackParamUse,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let captures_awaited = frame.references_awaited_callback(references);
        if param_use.unawaited
            || (param_use.is_async && captures_awaited)
            || frame.references_fixture(references)
        {
            return Err(INLINE_CALLBACK);
        }
        Ok((
            NavValue::Callback(param_use.awaited || captures_awaited),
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
        if values.iter().any(is_pending_or_awaited_callback) {
            return if awaited {
                Err(INLINE_CALLBACK)
            } else {
                Ok((NavValue::PendingCallback, nav))
            };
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

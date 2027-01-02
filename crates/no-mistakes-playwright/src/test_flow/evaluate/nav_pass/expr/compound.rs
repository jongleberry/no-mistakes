use super::is_pending_or_awaited_callback;
use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::handles::INLINE_CALLBACK;
use crate::test_flow::{
    CallbackKind, CallbackParamUse, ContainerFacts, ContainerReferences, Value,
};
use std::rc::Rc;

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
            if values.iter().any(super::has_unproven_closure) {
                return Err(INLINE_CALLBACK);
            }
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
        definition: Option<&std::sync::Arc<crate::test_flow::Function>>,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let captures = frame.references_callback_kind(references);
        let captures_fixture = frame.references_fixture(references);
        if let Some(function) =
            definition.filter(|_| crate::test_flow::evaluate::closure::executable_refs(references))
        {
            return Ok((
                NavValue::Closure(Rc::new(
                    crate::test_flow::evaluate::closure::CallbackClosure {
                        file: frame.file,
                        function: function.clone(),
                        kind: crate::test_flow::evaluate::closure::closure_kind(
                            param_use,
                            captures,
                            captures_fixture,
                        ),
                        captures_fixture,
                        unproven: crate::test_flow::evaluate::closure::unproven(
                            param_use,
                            captures,
                            captures_fixture,
                        ),
                        captures: crate::test_flow::evaluate::closure::capture_values(
                            &frame.bindings,
                            references,
                        ),
                    },
                )),
                NavCount::Exact(0),
            ));
        }
        if param_use.unawaited
            || (param_use.is_async && captures != CallbackKind::Safe)
            || captures_fixture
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
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (values, nav) = self.eval_args(frame, elements, line)?;
        if values
            .iter()
            .any(crate::test_flow::evaluate::contains_pending_callback)
        {
            return Err(INLINE_CALLBACK);
        }
        Ok((NavValue::Sequence(values.into()), nav))
    }

    pub(super) fn eval_await(
        &mut self,
        frame: &NavFrame<'a>,
        inner: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (value, nav) = self.eval_value(frame, inner, line)?;
        if !matches!(value, NavValue::Sequence(_)) && is_pending_or_awaited_callback(&value) {
            return Err(INLINE_CALLBACK);
        }
        Ok((value, nav))
    }
}

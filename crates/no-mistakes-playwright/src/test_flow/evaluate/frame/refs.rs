use super::super::calls::{
    callback_kind, is_opaque, is_pending_or_awaited_callback, tracked_container_fixture,
};
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::{evaluate::helpers, BindingTarget, Value};
use crate::test_flow::{CallbackKind, ContainerFacts, ContainerReferences};

impl<'a> Frame<'a> {
    fn invokes_callback(&self, refs: &ContainerReferences) -> bool {
        refs.invokes_inline
            || refs.invoked_bindings.iter().any(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|value| super::super::calls::is_immediate_call(value, &[]))
            })
    }

    pub(super) fn check_container_operations(
        &self,
        container: &ContainerFacts,
    ) -> Result<(), &'static str> {
        if self.invokes_callback(&container.operations) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        if self.touches_fixture(&container.operations)
            || container.locator_receivers.iter().any(|receiver| {
                self.bindings.get(receiver).is_some_and(|binding| {
                    tracked_container_fixture(binding)
                        && !matches!(binding, Runtime::Page(_) | Runtime::Locator(_))
                })
            })
        {
            return Err("could not analyze Playwright operations inside an object or array");
        }
        Ok(())
    }

    pub(super) fn references_tracked(&self, refs: &ContainerReferences) -> bool {
        (refs.uses_this && self.object.is_some())
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(tracked_container_fixture))
    }

    pub(in crate::test_flow::evaluate) fn references_fixture_op(
        &self,
        refs: &ContainerReferences,
    ) -> bool {
        self.invokes_callback(refs) || self.touches_fixture(refs)
    }

    fn touches_fixture(&self, refs: &ContainerReferences) -> bool {
        self.references_tracked(refs)
            || refs.active_hook_object
            || refs.active_bindings.iter().any(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|value| is_opaque(value) || is_pending_or_awaited_callback(value))
            })
    }

    pub(super) fn references_fixture(&self, refs: &ContainerReferences) -> bool {
        self.references_tracked(refs)
            || refs.uses_hook_object
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(is_opaque))
    }

    pub(super) fn references_callback_kind(&self, refs: &ContainerReferences) -> CallbackKind {
        refs.bindings
            .iter()
            .filter_map(|id| self.bindings.get(id).map(callback_kind))
            .max()
            .unwrap_or(CallbackKind::Safe)
    }

    pub(super) fn check_test_return(&self, value: &Runtime<'_>) -> Result<(), &'static str> {
        if self.helper.is_none() && self.object.is_none() && is_pending_or_awaited_callback(value) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(())
    }

    pub(super) fn eval_callback(
        &self,
        references: &ContainerReferences,
        param_use: crate::test_flow::CallbackParamUse,
    ) -> Result<Runtime<'a>, &'static str> {
        let captures = self.references_callback_kind(references);
        if param_use.unawaited
            || (param_use.is_async && captures != CallbackKind::Safe)
            || self.references_fixture(references)
        {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(Runtime::Callback(param_use.kind.max(captures)))
    }

    pub(super) fn eval_await(
        &self,
        inner: &crate::test_flow::Value,
        line: Option<u32>,
        modules: &dyn super::Modules<'a>,
        effects: &mut super::Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let value = self.value(inner, line, modules, effects)?;
        if is_pending_or_awaited_callback(&value) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(value)
    }

    pub(in crate::test_flow::evaluate) fn eval_binding(
        &self,
        target: &BindingTarget,
        value: &Value,
        line: u32,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        if let Value::Callback(references, usage) = value {
            // Binding a function defers its effects until invocation.
            return Ok(self
                .eval_callback(references, *usage)
                .unwrap_or(Runtime::Callback(CallbackKind::ImmediateOp)));
        }
        let result = self.value(value, Some(line), modules, effects)?;
        if let (BindingTarget::Object(_), Value::Container(container)) = (target, value) {
            if let Some(properties) = &container.record {
                return helpers::eval_record(properties, result, &mut |field| {
                    self.value(field, Some(line), modules, effects)
                });
            }
        }
        Ok(result)
    }
}

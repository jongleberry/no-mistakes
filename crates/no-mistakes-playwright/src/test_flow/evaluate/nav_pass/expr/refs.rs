use super::super::{NavFrame, NavValue};
use crate::test_flow::{CallbackKind, ContainerFacts, ContainerReferences};

impl NavFrame<'_> {
    /// A helper's condition may read the page; a test's may not touch it at all.
    pub(in super::super) fn refuses(&self, condition: &ContainerReferences) -> bool {
        let opaque = || {
            condition.calls_other
                || condition.read_roots.iter().any(|id| {
                    !matches!(
                        self.bindings.get(id),
                        Some(NavValue::Page(_) | NavValue::Locator(_) | NavValue::FrameLocator(_))
                    )
                })
        };
        (self.helper.is_none() || opaque()) && self.references_fixture_op(condition)
    }

    fn invokes_callback(&self, refs: &ContainerReferences) -> bool {
        refs.invokes_inline
            || refs.invoked_bindings.iter().any(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|value| is_immediate_call(value, &[]))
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
                    tracked_fixture(binding)
                        && !matches!(binding, NavValue::Page(_) | NavValue::Locator(_))
                })
            })
        {
            return Err("could not analyze Playwright operations inside an object or array");
        }
        Ok(())
    }

    pub(in super::super) fn references_tracked(&self, refs: &ContainerReferences) -> bool {
        (refs.uses_this && self.object.is_some())
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(tracked_fixture))
    }

    pub(in super::super) fn references_fixture_op(&self, refs: &ContainerReferences) -> bool {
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

    pub(in super::super) fn references_fixture(&self, refs: &ContainerReferences) -> bool {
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

    pub(in super::super) fn check_test_return(
        &self,
        value: &NavValue<'_>,
    ) -> Result<(), &'static str> {
        if self.helper.is_none() && self.object.is_none() && is_pending_or_awaited_callback(value) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok(())
    }
}

pub(in super::super) fn is_fixture_container(value: &NavValue<'_>) -> bool {
    matches!(value, NavValue::ContainerWithFixture)
        || matches!(value, NavValue::Sequence(items) if items.iter().any(carries_fixture))
        || matches!(value, NavValue::Record(record) if record.any(carries_fixture))
}

pub(in super::super) fn carries_fixture(value: &NavValue<'_>) -> bool {
    matches!(
        value,
        NavValue::Page(_)
            | NavValue::Keyboard(_)
            | NavValue::Mouse(_)
            | NavValue::Locator(_)
            | NavValue::FrameLocator(_)
            | NavValue::Context
            | NavValue::Object(_)
            | NavValue::ContainerWithFixture
    ) || matches!(value, NavValue::Record(record) if record.any(carries_fixture))
        || matches!(value, NavValue::Sequence(items) if items.iter().any(carries_fixture))
}

fn tracked_fixture(value: &NavValue<'_>) -> bool {
    carries_fixture(value) || matches!(value, NavValue::Assertion)
}

pub(in super::super) fn callback_kind(value: &NavValue<'_>) -> CallbackKind {
    match value {
        NavValue::Callback(kind) | NavValue::CallbackContainer(kind) => *kind,
        NavValue::PendingCallback | NavValue::PendingAssertion => CallbackKind::PendingOp,
        NavValue::Sequence(items) => items
            .iter()
            .map(callback_kind)
            .max()
            .unwrap_or(CallbackKind::Safe),
        NavValue::Record(record) => record.max_callback_kind(callback_kind),
        _ => CallbackKind::Safe,
    }
}

pub(in super::super) fn is_awaited_callback_call(
    target: &NavValue<'_>,
    args: &[NavValue<'_>],
) -> bool {
    is_pending_or_awaited_callback(target) || args.iter().any(is_pending_or_awaited_callback)
}

pub(in super::super) fn bind_callback_kind(
    kind: CallbackKind,
    args: &[NavValue<'_>],
) -> CallbackKind {
    args.iter().map(callback_kind).fold(kind, Ord::max)
}

pub(in super::super) fn has_awaited_callback(value: &NavValue<'_>) -> bool {
    match value {
        NavValue::Callback(kind) | NavValue::CallbackContainer(kind) => *kind != CallbackKind::Safe,
        NavValue::Sequence(items) => items.iter().any(has_awaited_callback),
        NavValue::Record(record) => record.any(has_awaited_callback),
        _ => false,
    }
}

pub(in super::super) fn is_pending_or_awaited_callback(value: &NavValue<'_>) -> bool {
    callback_kind(value) != CallbackKind::Safe
}

pub(in super::super) fn is_pending_call(target: &NavValue<'_>, args: &[NavValue<'_>]) -> bool {
    callback_kind(target) >= CallbackKind::PendingOp
        || args
            .iter()
            .any(|arg| callback_kind(arg) >= CallbackKind::PendingOp)
}

pub(in super::super) fn is_immediate_call(target: &NavValue<'_>, args: &[NavValue<'_>]) -> bool {
    callback_kind(target) >= CallbackKind::PendingOp
        || args
            .iter()
            .any(|arg| callback_kind(arg) == CallbackKind::ImmediateOp)
}

pub(in super::super) fn pending_call_result<'a>(
    target: &NavValue<'a>,
    args: &[NavValue<'a>],
    awaited: bool,
) -> Result<NavValue<'a>, &'static str> {
    if (awaited && is_awaited_callback_call(target, args)) || is_immediate_call(target, args) {
        Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK)
    } else if is_pending_call(target, args) {
        Ok(NavValue::PendingCallback)
    } else {
        Ok(NavValue::Other)
    }
}

fn is_opaque(value: &NavValue<'_>) -> bool {
    matches!(value, NavValue::OpaqueFixture)
}

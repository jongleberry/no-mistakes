use super::super::{NavFrame, NavValue};
use crate::test_flow::{ContainerFacts, ContainerReferences};

impl NavFrame<'_> {
    /// A helper's condition may read the page; a test's may not touch it at all.
    pub(in crate::test_flow::evaluate::nav_pass) fn refuses(
        &self,
        condition: &ContainerReferences,
    ) -> bool {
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

    pub(super) fn check_container_operations(
        &self,
        container: &ContainerFacts,
    ) -> Result<(), &'static str> {
        if self.references_fixture_op(&container.operations)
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

    pub(in crate::test_flow::evaluate::nav_pass) fn references_tracked(
        &self,
        refs: &ContainerReferences,
    ) -> bool {
        (refs.uses_this && self.object.is_some())
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(tracked_fixture))
    }

    pub(in crate::test_flow::evaluate::nav_pass) fn references_fixture_op(
        &self,
        refs: &ContainerReferences,
    ) -> bool {
        self.references_tracked(refs)
            || refs.active_hook_object
            || refs.active_bindings.iter().any(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|value| is_opaque(value) || is_pending_or_awaited_callback(value))
            })
    }

    pub(in crate::test_flow::evaluate::nav_pass) fn references_fixture(
        &self,
        refs: &ContainerReferences,
    ) -> bool {
        self.references_tracked(refs)
            || refs.uses_hook_object
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(is_opaque))
    }

    pub(super) fn references_awaited_callback(&self, refs: &ContainerReferences) -> bool {
        refs.bindings.iter().any(|id| {
            self.bindings
                .get(id)
                .is_some_and(is_pending_or_awaited_callback)
        })
    }

    pub(in crate::test_flow::evaluate::nav_pass) fn check_test_return(
        &self,
        value: &NavValue<'_>,
    ) -> Result<(), &'static str> {
        if self.helper.is_none() && self.object.is_none() && is_pending_or_awaited_callback(value) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok(())
    }
}

pub(in crate::test_flow::evaluate::nav_pass) fn is_fixture_container(value: &NavValue<'_>) -> bool {
    matches!(value, NavValue::ContainerWithFixture)
        || matches!(value, NavValue::Sequence(items) if items.iter().any(carries_fixture))
        || matches!(value, NavValue::Record(record) if record.any(carries_fixture))
}

pub(in crate::test_flow::evaluate::nav_pass) fn carries_fixture(value: &NavValue<'_>) -> bool {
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

pub(in crate::test_flow::evaluate::nav_pass) fn has_awaited_callback(value: &NavValue<'_>) -> bool {
    match value {
        NavValue::Callback(true) | NavValue::CallbackContainer => true,
        NavValue::Sequence(items) => items.iter().any(has_awaited_callback),
        NavValue::Record(record) => record.any(has_awaited_callback),
        _ => false,
    }
}

pub(in crate::test_flow::evaluate::nav_pass) fn is_pending_or_awaited_callback(
    value: &NavValue<'_>,
) -> bool {
    match value {
        NavValue::PendingCallback => true,
        NavValue::Sequence(items) => items.iter().any(is_pending_or_awaited_callback),
        NavValue::Record(record) => record.any(is_pending_or_awaited_callback),
        _ => has_awaited_callback(value),
    }
}

pub(in crate::test_flow::evaluate::nav_pass) fn is_pending_call(
    target: &NavValue<'_>,
    args: &[NavValue<'_>],
) -> bool {
    is_pending_or_awaited_callback(target) || args.iter().any(is_pending_or_awaited_callback)
}

pub(in crate::test_flow::evaluate::nav_pass) fn pending_call_result<'a>(
    target: &NavValue<'a>,
    args: &[NavValue<'a>],
    awaited: bool,
) -> Result<NavValue<'a>, &'static str> {
    if is_pending_call(target, args) {
        if awaited {
            Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK)
        } else {
            Ok(NavValue::PendingCallback)
        }
    } else {
        Ok(NavValue::Other)
    }
}

fn is_opaque(value: &NavValue<'_>) -> bool {
    matches!(value, NavValue::OpaqueFixture)
}

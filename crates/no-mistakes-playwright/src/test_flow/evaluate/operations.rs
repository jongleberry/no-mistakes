use super::{
    handles::{Handle, INLINE_CALLBACK},
    helpers::HelperValue,
    FxHashMap, SymbolId,
};
use crate::test_flow::{CallbackKind, ContainerFacts, ContainerReferences};

impl ContainerReferences {
    pub(super) fn invokes_callback<T: HelperValue>(
        &self,
        bindings: &FxHashMap<SymbolId, T>,
    ) -> bool {
        self.invokes_inline
            || self.invoked_bindings.iter().any(|id| {
                bindings
                    .get(id)
                    .is_some_and(|value| value.callback_kind() >= CallbackKind::PendingOp)
            })
    }
}

impl ContainerFacts {
    pub(super) fn check_operations<T: HelperValue>(
        &self,
        bindings: &FxHashMap<SymbolId, T>,
        touches_fixture: bool,
        tracked: fn(&T) -> bool,
    ) -> Result<(), &'static str> {
        if self.operations.invokes_callback(bindings) {
            return Err(INLINE_CALLBACK);
        }
        if touches_fixture
            || self.locator_receivers.iter().any(|receiver| {
                bindings.get(receiver).is_some_and(|binding| {
                    tracked(binding)
                        && !matches!(binding.handle(), Some(Handle::Page | Handle::Locator))
                })
            })
        {
            return Err("could not analyze Playwright operations inside an object or array");
        }
        Ok(())
    }
}

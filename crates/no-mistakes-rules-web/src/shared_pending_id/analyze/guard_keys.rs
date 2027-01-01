//! Distinct row keys are scoped to one state instance or one opaque hook slot.
use super::match_pair::{self, ResolvedState};
use super::{RowGuard, ValueSource};
use crate::shared_pending_id::facts::{RowKey, SlotKey};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;

#[derive(PartialEq, Eq, Hash)]
enum GuardSource {
    State(PathBuf, String, usize, match_pair::keys::CallPath),
    HookSlot(usize, SlotKey),
}

impl GuardSource {
    fn state(st: &match_pair::ResolvedState<'_>) -> Self {
        Self::State(
            st.owner_file.clone(),
            st.owner_unit.name.clone(),
            st.state.id,
            st.calls.clone(),
        )
    }
}

#[derive(Default)]
pub(super) struct GuardKeys(FxHashMap<GuardSource, FxHashSet<String>>);

impl GuardKeys {
    pub(super) fn record(
        &mut self,
        guard: &RowGuard,
        source: &ValueSource,
        row: &RowKey,
        state: Option<&ResolvedState<'_>>,
    ) {
        if let Some(key) = key(guard, source, state) {
            self.0.entry(key).or_default().insert(row.fingerprint());
        }
    }

    pub(super) fn multi_row(
        &self,
        guard: &RowGuard,
        source: &ValueSource,
        state: Option<&ResolvedState<'_>>,
    ) -> bool {
        key(guard, source, state).is_some_and(|key| {
            guard.in_list || self.0.get(&key).is_some_and(|keys| keys.len() >= 2)
        })
    }
}

fn key(
    guard: &RowGuard,
    source: &ValueSource,
    state: Option<&ResolvedState<'_>>,
) -> Option<GuardSource> {
    if let Some(st) = state {
        return Some(GuardSource::state(st));
    }
    let ValueSource::HookSlot { call_id, slot } = source else {
        return None;
    };
    guard.action.as_ref()?;
    (!guard.global_locked_sources.contains(source))
        .then(|| GuardSource::HookSlot(*call_id, slot.clone()))
}

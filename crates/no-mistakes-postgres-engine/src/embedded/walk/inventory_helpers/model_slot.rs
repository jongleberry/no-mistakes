//! Which executor of a helper the caller's argument is.

use super::model::{ExecutorOrigin, ExecutorSlot};

pub(super) fn origin_matches_slot(origin: &ExecutorOrigin, slot: &ExecutorSlot) -> bool {
    match (origin, slot) {
        (ExecutorOrigin::Param(_), ExecutorSlot::Positional(_)) => true,
        (ExecutorOrigin::ParamProp(_, prop), ExecutorSlot::Positional(_)) => prop == "query",
        (ExecutorOrigin::ParamMember(..), ExecutorSlot::Positional(_)) => true,
        (
            ExecutorOrigin::ParamProp(_, prop) | ExecutorOrigin::ParamMember(_, prop),
            ExecutorSlot::OptionProperty(_, slot_prop) | ExecutorSlot::OptionHolder(_, slot_prop),
        ) => prop == slot_prop,
        _ => false,
    }
}

/// Whether what a helper hands to the next one is followed there.
pub(super) fn passes_on(
    origin: &ExecutorOrigin,
    slot: &ExecutorSlot,
    target: &ExecutorSlot,
) -> bool {
    origin_matches_slot(origin, slot)
        // `{ query, client: query.client }`: passed on under its own name.
        || matches!(
            (origin, slot, target),
            (
                ExecutorOrigin::ParamProp(_, prop),
                ExecutorSlot::Positional(_),
                ExecutorSlot::OptionProperty(_, key),
            ) if prop == key
        )
}

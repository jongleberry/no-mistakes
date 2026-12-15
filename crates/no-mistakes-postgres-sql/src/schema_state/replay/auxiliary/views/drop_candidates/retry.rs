use crate::schema_state::{SchemaState, SchemaView};

// A definite retry removes the same dependents in either branch only while
// the root and every reachable definition still have their original identity.
pub(super) fn already_cascaded(
    state: &SchemaState,
    root: &(String, String),
    view: &SchemaView,
) -> bool {
    let Some(step) = view.cascade_step else {
        return false;
    };
    let keys =
        super::super::dependents::dependent_view_keys(state, std::slice::from_ref(root), false);
    keys.iter().all(|key| {
        !state.possible_tables.contains_key(key)
            && state.relations.get(key).is_some_and(|relation| {
                relation
                    .provenance
                    .replay_step
                    .is_some_and(|defined| defined < step)
                    && relation
                        .view
                        .as_ref()
                        .is_some_and(|view| !view.identity_uncertain)
            })
    }) && !state.opaque_statements.iter().any(|gap| {
        gap.replay_step != Some(step) && gap.target.as_ref().is_none_or(|key| keys.contains(key))
    })
}

use super::{RelationKey, SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay::auxiliary::views) fn invalidate(
    state: &mut SchemaState,
    targets: Vec<RelationKey>,
    at: &SchemaProvenance,
) {
    for key in &targets {
        if let Some(view) = state
            .relations
            .get_mut(key)
            .and_then(|rel| rel.view.as_mut())
        {
            view.identity_uncertain = true;
        }
    }
    super::invalidate_targets(state, targets, at);
}

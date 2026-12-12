use super::{RelationKey, SchemaProvenance, SchemaState};

pub(in super::super) fn record_rename(state: &mut SchemaState, source: &RelationKey, new: &str) {
    let destination = (source.0.clone(), new.to_owned());
    for view in state
        .relations
        .values_mut()
        .filter_map(|rel| rel.view.as_mut())
    {
        if view.dependencies.contains(source) && !view.dependencies.contains(&destination) {
            view.conditional_renames
                .insert((source.0.clone(), source.1.clone(), new.to_owned()));
        }
    }
}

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

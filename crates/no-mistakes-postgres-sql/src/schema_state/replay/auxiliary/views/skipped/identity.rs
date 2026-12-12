use super::{RelationKey, SchemaProvenance, SchemaState};
use crate::schema_state::{ConditionalRename, SchemaView};

pub(in super::super) fn record_rename(state: &mut SchemaState, source: &RelationKey, new: &str) {
    let destination = (source.0.clone(), new.to_owned());
    if state.relations.get(&destination).is_some_and(|relation| {
        relation
            .view
            .as_ref()
            .is_none_or(SchemaView::has_proven_presence)
    }) {
        return;
    }
    // Capture column evidence before the conditional DDL invalidates it.
    let dependents = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            let view = relation.view.as_ref()?;
            if !view.dependencies.contains(source) || view.dependencies.contains(&destination) {
                return None;
            }
            let unshadowed = view.dependencies_complete
                && view.dependencies.iter().all(|key| {
                    state.relations.get(key).is_some_and(|rel| {
                        rel.coverage.columns.is_proven()
                            && rel
                                .columns
                                .iter()
                                .all(|col| col.name != source.1 && col.name != new)
                    })
                });
            Some((key.clone(), unshadowed))
        })
        .collect::<Vec<_>>();
    for (key, unshadowed_row_names) in dependents {
        let view = state
            .relations
            .get_mut(&key)
            .and_then(|rel| rel.view.as_mut())
            .expect("dependent view");
        view.conditional_renames.insert(ConditionalRename {
            source: source.clone(),
            destination: destination.clone(),
            unshadowed_row_names,
        });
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

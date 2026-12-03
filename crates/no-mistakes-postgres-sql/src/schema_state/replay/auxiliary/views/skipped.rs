use super::dependents::dependent_view_keys;
use super::{view_kind, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event};

pub(in crate::schema_state::replay::auxiliary) fn invalidate_view_mutation(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    let (name, kind, cascade) = match event {
        Event::DropView {
            name,
            materialized,
            cascade,
            ..
        } => (name, view_kind(*materialized), *cascade),
        Event::CreateView(view) if view.replace => {
            (&view.name, view_kind(view.materialized), false)
        }
        _ => return,
    };
    let targets: Vec<RelationKey> = state
        .relations
        .iter()
        .filter(|((schema, relation), rel)| {
            name.name == *relation
                && name
                    .schema
                    .as_ref()
                    .is_none_or(|selected| selected == schema)
                && rel.kind == kind
        })
        .map(|(key, _)| key.clone())
        .collect();
    let affected = if cascade {
        let views = dependent_view_keys(state, &targets);
        super::super::relations::invalidate_policy_relation_references(state, &views, at);
        views
    } else {
        targets.into_iter().collect()
    };
    for key in affected {
        if let Some(view) = state
            .relations
            .get_mut(&key)
            .and_then(|rel| rel.view.as_mut())
        {
            view.definition_stale = true;
        }
    }
}

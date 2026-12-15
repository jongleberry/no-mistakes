use super::{resolve, view_kind, RelationKey};
use crate::schema_state::{
    SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName,
    SqlSchemaAuxiliaryEvent as Event,
};

mod cascade;
pub(super) use cascade::retire_cascade_destinations;

pub(in crate::schema_state::replay::auxiliary) fn rename(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    let Event::RenameView {
        name,
        new,
        materialized,
        if_exists,
        conditional,
    } = event
    else {
        unreachable!("only view renames are routed here");
    };
    let kind = view_kind(*materialized);
    let mut candidates = super::super::super::possible_tables::bindings(state, name);
    let single_binding = candidates.len() == 1
        && (name.schema.is_some()
            || !super::super::super::possible_tables::earlier_untracked_binding(
                state,
                &candidates[0].0,
                &name.name,
            ));
    candidates.retain(|key| may_be_view(state, key, kind));
    let categories = event.affected_categories();
    if candidates.is_empty() {
        if !if_exists {
            resolve::poison_all_defined(
                state,
                &categories,
                "ALTER VIEW target cannot be resolved statically",
                at,
            );
        }
        return;
    }
    if let [key] = candidates.as_slice() {
        if *conditional && single_binding && state.relations.contains_key(key) {
            super::skipped::identity::record_rename(state, key, new);
        }
        // A qualified rename vacates the source even if IF EXISTS skips an absent view.
        let destination = (key.0.clone(), new.clone());
        let qualified_move = name.schema.is_some()
            && !state.relations.contains_key(&destination)
            && !state.possible_tables.contains_key(&destination);
        if !conditional
            && single_binding
            && !state.possible_tables.contains_key(key)
            && state.relations.get(key).is_some_and(|rel| {
                rel.kind == kind
                    && rel
                        .view
                        .as_ref()
                        .is_some_and(|view| qualified_move || view.has_proven_presence())
            })
        {
            if !state.relations.contains_key(&destination) {
                // Earlier conditional destinations still refer to this same definition.
                for rename in state.possible_view_renames.values_mut() {
                    if rename.source == *key {
                        rename.source.clone_from(&destination);
                    }
                }
                super::super::super::alter::rename_relation(
                    state,
                    key.clone(),
                    new,
                    name.schema.is_some(),
                    at,
                );
                if qualified_move && key.0 != "pg_temp" {
                    state.dropped_tables.insert(key.clone(), at.clone());
                }
            }
            return;
        }
    }
    let reason = "conditional ALTER VIEW statement may execute";
    for key in &candidates {
        let destination = (key.0.clone(), new.clone());
        cascade::record_destination(state, key, &destination, kind, at);
        super::binding::record_possible_destination(state, key, destination.clone(), kind);
        for (schema, name) in [key.clone(), destination] {
            let target = SqlQualifiedName {
                schema: Some(schema),
                name,
            };
            resolve::apply_scoped_opaque(state, &target, &categories, reason, at);
        }
        super::super::super::dependencies::invalidate_renamed_relation_expressions(
            state,
            key.clone(),
            at,
        );
    }
    super::skipped::identity::invalidate(state, candidates, at);
}

fn may_be_view(state: &SchemaState, key: &RelationKey, kind: SchemaRelationKind) -> bool {
    state.relations.get(key).is_some_and(|rel| rel.kind == kind)
        || (state.possible_tables.contains_key(key)
            && state
                .possible_creation_kinds
                .get(key)
                .is_some_and(|kinds| kinds.contains(&kind)))
}

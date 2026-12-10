use super::skipped::invalidate_targets;
use super::{resolve, view_kind};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaAuxiliaryEvent as Event,
};

pub(in crate::schema_state::replay::auxiliary) fn set_schema(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    let Event::SetViewSchema {
        name,
        schema,
        materialized,
        if_exists,
        conditional,
    } = event
    else {
        unreachable!("only view schema moves are routed here");
    };
    let key = resolve::relation_key(state, name)
        .filter(|key| state.relations[key].kind == view_kind(*materialized));
    let Some(key) = key else {
        let candidates = super::super::super::possible_tables::bindings(state, name);
        if let Some(source) = candidates
            .iter()
            .find(|key| state.possible_tables.contains_key(*key))
        {
            let destination = (schema.clone(), name.name.clone());
            record_destination(state, source, destination, *materialized, at);
        } else if !if_exists {
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "ALTER VIEW target cannot be resolved statically",
                at,
            );
        }
        return;
    };
    let new_key = (schema.clone(), key.1.clone());
    if *conditional {
        record_destination(state, &key, new_key, *materialized, at);
        invalidate_targets(state, vec![key], at);
        resolve::apply_opaque(
            state,
            Some(name),
            &event.affected_categories(),
            "conditional ALTER VIEW statement may execute",
            at,
        );
    } else if !state.relations.contains_key(&new_key) {
        if let Some(mut relation) = state.relations.remove(&key) {
            relation.schema.clone_from(schema);
            state.relations.insert(new_key.clone(), relation);
            super::columns::rename_relation_dependency(state, &key, &new_key, at);
        }
    }
}

fn record_destination(
    state: &mut SchemaState,
    source: &(String, String),
    destination: (String, String),
    materialized: bool,
    at: &SchemaProvenance,
) {
    if materialized {
        let mut indexes = state
            .possible_moved_indexes
            .get(source)
            .cloned()
            .unwrap_or_default();
        if let Some(relation) = state.relations.get(source) {
            indexes.names.extend(relation.indexes.keys().cloned());
            indexes.incomplete |= !relation.coverage.indexes.is_proven()
                || relation.indexes.values().any(|index| index.name_uncertain);
        } else if !state.possible_moved_indexes.contains_key(source) {
            indexes.incomplete = true;
        }
        let moved = state
            .possible_moved_indexes
            .entry(destination.clone())
            .or_default();
        moved.names.extend(indexes.names);
        moved.incomplete |= indexes.incomplete;
    }
    super::binding::record_possible_destination(state, source, destination.clone());
    let target = SqlQualifiedName {
        schema: Some(destination.0),
        name: destination.1,
    };
    resolve::apply_scoped_opaque(
        state,
        &target,
        &[Cat::Columns, Cat::Indexes],
        "view may move into this namespace",
        at,
    );
}

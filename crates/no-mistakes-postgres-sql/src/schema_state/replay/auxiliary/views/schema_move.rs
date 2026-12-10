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
    let destination = (schema.clone(), name.name.clone());
    if super::super::super::guards::proven_occupied_name(state, &destination.0, &destination.1) {
        return;
    }
    let kind = view_kind(*materialized);
    let candidates: Vec<_> = super::super::super::possible_tables::bindings(state, name)
        .into_iter()
        .filter(|key| {
            state.possible_tables.contains_key(key)
                || state
                    .relations
                    .get(key)
                    .is_some_and(|relation| relation.kind == kind)
        })
        .collect();
    if candidates.is_empty() {
        if !if_exists {
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "ALTER VIEW target cannot be resolved statically",
                at,
            );
        }
        return;
    }
    if let [source] = candidates.as_slice() {
        if !conditional
            && !state.possible_tables.contains_key(source)
            && state.relations.get(source).is_some_and(|relation| {
                relation.kind == kind
                    && relation
                        .view
                        .as_ref()
                        .is_some_and(|view| view.has_proven_presence())
            })
            && !state.relations.contains_key(&destination)
            && !super::super::super::names::possibly_occupied(state, schema, &name.name)
        {
            let mut relation = state.relations.remove(source).expect("resolved view");
            relation.schema.clone_from(schema);
            state.relations.insert(destination.clone(), relation);
            super::columns::rename_relation_dependency(state, source, &destination, at);
            return;
        }
    }
    for source in candidates {
        if source != destination {
            let target = SqlQualifiedName {
                schema: Some(source.0.clone()),
                name: source.1.clone(),
            };
            record_destination(state, &source, destination.clone(), *materialized, at);
            invalidate_targets(state, vec![source], at);
            resolve::apply_scoped_opaque(
                state,
                &target,
                &event.affected_categories(),
                "conditional ALTER VIEW statement may execute",
                at,
            );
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
        if let Some(relation) = state
            .relations
            .get(source)
            .filter(|relation| relation.kind == view_kind(true))
        {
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
    super::binding::record_possible_destination(
        state,
        source,
        destination.clone(),
        view_kind(materialized),
    );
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

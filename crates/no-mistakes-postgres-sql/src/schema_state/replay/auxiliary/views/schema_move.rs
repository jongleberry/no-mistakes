use super::skipped::identity;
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
            state.sync_relation_namespace(source);
            relation.schema.clone_from(schema);
            state.relations.insert(destination.clone(), relation);
            state.sync_relation_namespace(&destination);
            state.retarget_opaque_statements(source, &destination);
            super::columns::rename_relation_dependency(state, source, &destination, at);
            return;
        }
    }
    // PostgreSQL moves only the first search-path binding that exists. With
    // one candidate the object either does not exist or moves, so its gaps
    // follow it. With several, any candidate after the first may stay put, so
    // its gaps must survive in the source schema; the destination uncertainty
    // is recorded separately by record_destination either way.
    let proven_single_target = candidates.len() == 1;
    for source in candidates {
        if source != destination {
            let target = SqlQualifiedName {
                schema: Some(source.0.clone()),
                name: source.1.clone(),
            };
            record_destination(state, &source, destination.clone(), *materialized, at);
            identity::invalidate(state, vec![source.clone()], at);
            resolve::apply_scoped_opaque(
                state,
                &target,
                &event.affected_categories(),
                "conditional ALTER VIEW statement may execute",
                at,
            );
            if !conditional && proven_single_target {
                state.retarget_opaque_statements(&source, &destination);
            }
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
    state
        .possible_moved_indexes
        .entry(destination.clone())
        .or_default();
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
        if indexes.incomplete {
            moved.incomplete = true;
            moved.cleared.clear();
        }
    }
    super::binding::record_possible_destination(
        state,
        source,
        destination.clone(),
        view_kind(materialized),
    );
    let categories = &[Cat::Columns, Cat::Indexes];
    let reason = "view may move into this namespace";
    if state.relations.contains_key(&destination) {
        let target = SqlQualifiedName {
            schema: Some(destination.0),
            name: destination.1,
        };
        resolve::apply_scoped_opaque(state, &target, categories, reason, at);
    } else {
        resolve::record_query_catalog_gap(state, destination, categories, reason, at);
    }
}

pub(super) fn record_unresolved_destination(
    state: &mut SchemaState,
    schema: &str,
    name: &str,
    materialized: bool,
) {
    let destination = (schema.to_owned(), name.to_owned());
    super::super::super::apply_table::invalidate_dropped_name(state, Some(schema), name);
    state.record_possible_creation_kind(destination.clone(), view_kind(materialized));
    let indexes = state
        .possible_moved_indexes
        .entry(destination.clone())
        .or_default();
    if materialized {
        indexes.incomplete = true;
        indexes.cleared.clear();
    }
    state.possible_tables.entry(destination).or_default();
}

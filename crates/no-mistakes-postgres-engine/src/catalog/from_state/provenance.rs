use super::{auxiliary::function_key, format_relation_key};
use crate::catalog::{locations::CatalogLocations, CatalogObjectRef};
use no_mistakes_postgres_sql::{SchemaRelationKind, SchemaState};

pub(in crate::catalog) fn migration_locations(
    locations: &mut CatalogLocations,
    state: &SchemaState,
    schema: Option<&str>,
) {
    locations.from_migrations = !state.migration_order.is_empty();
    for ((owner, name), relation) in &state.relations {
        if relation.temporary || schema.is_some_and(|schema| owner != schema) {
            continue;
        }
        let key = format_relation_key(owner, name, schema);
        if !relation.coverage.columns.is_proven() {
            locations.unknown_columns.insert(key.clone());
        }
        if !relation.coverage.triggers.is_proven() {
            locations.unknown_triggers.insert(key.clone());
        }
        record_index_columns(locations, relation, &key);
        let object = match relation.kind {
            SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable => {
                CatalogObjectRef::Table(key)
            }
            SchemaRelationKind::View => CatalogObjectRef::View(key),
            SchemaRelationKind::MaterializedView => CatalogObjectRef::MaterializedView(key),
        };
        locations
            .object_locations
            .insert(object, relation.provenance.clone());
    }
    for (key, function) in &state.functions {
        if function.has_proven_definition() && schema.is_none_or(|schema| key.schema == schema) {
            locations.object_locations.insert(
                CatalogObjectRef::Function(function_key(key, function, schema)),
                function.provenance.clone(),
            );
        }
    }
}

fn record_index_columns(
    locations: &mut CatalogLocations,
    relation: &no_mistakes_postgres_sql::SchemaRelation,
    table: &str,
) {
    if !relation.coverage.indexes.is_proven() || !relation.coverage.columns.is_proven() {
        return;
    }
    for index in relation.indexes.values().filter(|index| {
        index.proven
            && index.predicate.is_none()
            && index.access_method.eq_ignore_ascii_case("btree")
            && index.ast.as_ref().is_none_or(|ast| !ast.concurrently)
    }) {
        let Some(key) = index.keys.first().filter(|key| key.ordering_supported) else {
            continue;
        };
        let Some(column) = &key.column else {
            continue;
        };
        locations
            .indexed_columns
            .entry(table.to_owned())
            .or_default()
            .insert(column.clone());
        if index.unique && index.immediate {
            locations
                .unique_indexed_columns
                .entry(table.to_owned())
                .or_default()
                .insert(column.clone());
        }
    }
}

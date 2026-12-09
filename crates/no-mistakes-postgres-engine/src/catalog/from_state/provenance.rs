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

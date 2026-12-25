//! Which identifier columns still need a foreign key.
use super::{
    alias, alias_sql::has_uuid_generator, compile::Compiled, scan::ScanState, text::Policy, types,
};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;

pub(super) fn resolve_identifier_policy(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &CatalogColumn,
    object: &str,
    policy: Policy,
    state: &mut ScanState,
) -> Option<Policy> {
    if !matches!(policy, Policy::Identifier(_)) {
        return Some(policy);
    }
    defer_composite(compiled, catalog, table, column, object, state);
    if compiled.check_shared_primary_keys
        && alias::is_sole_primary_key(table, &column.name)
        && types::is_scalar_uuid(&column.data_type)
    {
        if constraints_uncertain(catalog, table, column) {
            state.unresolved_shared_pks.insert(object.to_string());
            return None;
        }
        return (!alias::is_foreign_key(table, &column.name) && !has_uuid_generator(column))
            .then_some(Policy::SharedPrimaryKey);
    }
    if compiled.check_composite_primary_keys && is_composite_primary_key(table, &column.name) {
        let needs_reference = compiled.check_generated_composite_primary_keys;
        // An identity number is the row's own; a generated UUID can stand in for a reference.
        let own_id = alias::is_identity(&column.identity)
            || (!needs_reference && has_uuid_generator(column));
        let quiet = own_id
            || constraints_uncertain(catalog, table, column)
            || alias::is_foreign_key(table, &column.name);
        return (!quiet).then_some(Policy::CompositePrimaryKey { needs_reference });
    }
    let exempt = constraints_uncertain(catalog, table, column)
        || alias::is_identity(&column.identity)
        || alias::is_primary_key(table, &column.name)
        || alias::is_foreign_key(table, &column.name);
    (!exempt).then_some(policy)
}

/// Unknown constraints can hide the key, so an exception waits instead of going stale.
pub(super) fn defer_composite(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &CatalogColumn,
    object: &str,
    state: &mut ScanState,
) {
    if compiled.check_composite_primary_keys
        && (constraints_uncertain(catalog, table, column)
            || (is_composite_primary_key(table, &column.name)
                && !catalog.shape_column_type_known(&table.name, &column.name)))
    {
        state.unresolved_composite_pks.insert(object.to_string());
    }
}

fn is_composite_primary_key(table: &CatalogTable, column: &str) -> bool {
    alias::is_primary_key(table, column) && !alias::is_sole_primary_key(table, column)
}

fn constraints_uncertain(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &CatalogColumn,
) -> bool {
    !catalog.shape_category_known(&table.name, Category::Constraints)
        || catalog
            .skipped()
            .dropped_foreign_key(&table.name, &column.name)
        || catalog
            .skipped()
            .dropped_primary_key_column(&table.name, &column.name)
}

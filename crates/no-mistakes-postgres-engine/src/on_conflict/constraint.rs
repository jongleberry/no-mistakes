//! Columns behind an `ON CONFLICT ON CONSTRAINT` arbiter.

use super::catalog_schema::strip_database_prefix;
use super::replays::{replayed, ConstraintReplays};
use super::temp_shadow::shadowing_key;
use crate::catalog::{decoded_parts, CatalogTable, SchemaCatalog};
use crate::types::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use std::path::Path;

/// The key columns of constraint `name` on the insert's target: from the catalog
/// when it declares the table, else from replaying the selected schema files.
pub(super) fn columns(
    name: &str,
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    catalog: Option<&SchemaCatalog>,
    replays: Option<&ConstraintReplays>,
) -> Option<Vec<String>> {
    let target = if insert.catalog_table.is_empty() {
        &insert.table
    } else {
        &insert.catalog_table
    };
    let shadowed = shadowing_key(insert, insert_path, schema).is_some();
    if let Some(catalog) = catalog.filter(|_| !shadowed) {
        let effective = strip_database_prefix(target, catalog)?;
        if let Some(table) = catalog.proven_relation(&effective) {
            return in_table(table, name);
        }
    }
    let replay = replayed(replays, insert, insert_path, schema);
    let inline = replay.as_ref().as_ref()?;
    let effective = strip_database_prefix(target, inline)?;
    in_table(inline.proven_relation(&effective)?, name)
}

pub(super) fn unproven_constraint(name: &str) -> String {
    format!("cannot prove source columns of generated arbiter behind constraint {name}")
}

fn in_table(table: &CatalogTable, name: &str) -> Option<Vec<String>> {
    let named = |stored: &str| decoded_parts(stored).pop().as_deref() == Some(name);
    if let Some(unique) = table.unique_constraints.iter().find(|u| named(&u.name)) {
        return Some(
            unique
                .columns
                .iter()
                .filter_map(|column| decoded_parts(column).pop())
                .collect(),
        );
    }
    let index = table
        .indexes
        .iter()
        .find(|index| index.constraint_backed && named(&index.name))?;
    index.keys.iter().map(|key| key.column.clone()).collect()
}

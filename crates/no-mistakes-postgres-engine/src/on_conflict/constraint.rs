//! Columns behind an `ON CONFLICT ON CONSTRAINT` arbiter.

use super::catalog_schema::strip_database_prefix;
use super::temp_shadow::shadowing_key;
use crate::catalog::{decoded_parts, CatalogTable, SchemaCatalog};
use crate::types::SqlSchemaFileFacts;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use no_mistakes_postgres_sql::SchemaState;
use std::path::Path;

/// The key columns of constraint `name` on the insert's target: from the catalog
/// when it declares the table, else from replaying the selected schema files.
pub(super) fn columns(
    name: &str,
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    catalog: Option<&SchemaCatalog>,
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
    let inline = replay(insert, insert_path, schema)?;
    let effective = strip_database_prefix(target, &inline)?;
    in_table(inline.proven_relation(&effective)?, name)
}

/// A SQL file sees the files before it and its own statements above the insert;
/// an application query sees every selected file.
fn replay(
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
) -> Option<SchemaCatalog> {
    let ordered_sql = schema.iter().any(|file| file.path == insert_path);
    let mut visible: Vec<SqlSchemaFileFacts> = schema
        .iter()
        .filter(|file| !ordered_sql || file.path.as_path() <= insert_path)
        .cloned()
        .collect();
    visible.sort_by(|left, right| left.path.cmp(&right.path));
    for file in visible.iter_mut().filter(|file| file.path == insert_path) {
        file.schema_events
            .retain(|event| (event.line, event.position_column) < (insert.line, insert.column));
    }
    let names: Vec<String> = visible
        .iter()
        .map(|file| RepoPath::slash_os_display(&file.path))
        .collect();
    let inputs: Vec<_> = names.iter().map(String::as_str).zip(&visible).collect();
    let state = SchemaState::from_named_files(&inputs);
    crate::catalog::supplement::static_projection(&state, None).ok()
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

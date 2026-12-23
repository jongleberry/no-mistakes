//! Arbiter columns a conflict update can read from the target row.
use super::catalog_schema::strip_database_prefix;
use super::{generated, generated_catalog, Catalog};
use crate::catalog::{plain_column, ResolvedArbiter};
use no_mistakes_postgres_sql::statement_facts::{
    SqlConflictArbiter, SqlInsertFact, SqlOnConflictFact,
};
use std::path::Path;

/// Empty unless the arbiter's columns are known, and also when the update
/// assigns a source of a generated arbiter column: a replay would then conflict
/// with no row, or with another one.
pub(super) fn of(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    path: &Path,
    catalog: &Catalog<'_>,
) -> Vec<String> {
    let reads_target = conflict.assignments.iter().any(|assignment| {
        assignment
            .part
            .as_ref()
            .is_some_and(|part| !part.is_empty())
    });
    if !reads_target {
        return Vec::new();
    }
    let (columns, stable) = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) => (columns.clone(), columns.clone()),
        // A column inside an index expression need not match the proposed one.
        SqlConflictArbiter::Expressions { columns, plain, .. } => (columns.clone(), plain.clone()),
        SqlConflictArbiter::Constraint(name) => {
            let columns = constraint_columns(insert, name, catalog);
            (columns.clone(), columns)
        }
        SqlConflictArbiter::Unknown => return Vec::new(),
    };
    let resolved = SqlOnConflictFact {
        arbiter: SqlConflictArbiter::Columns(columns),
        ..conflict.clone()
    };
    let sources = match catalog.schema_catalog {
        Some(schema) => generated_catalog::arbiter_source_columns(
            insert,
            &resolved,
            path,
            catalog.schema,
            schema,
        ),
        None => Ok(generated::arbiter_source_columns(
            insert,
            &resolved,
            catalog.schema,
        )),
    };
    let moved = sources.map_or(true, |sources| {
        sources.iter().any(|source| {
            conflict
                .assignments
                .iter()
                .any(|assignment| assignment.column.eq_ignore_ascii_case(source))
        })
    });
    if moved {
        Vec::new()
    } else {
        stable
    }
}

/// The columns of a named constraint, known only from a schema catalog.
fn constraint_columns(insert: &SqlInsertFact, name: &str, catalog: &Catalog<'_>) -> Vec<String> {
    let table = if insert.catalog_table.is_empty() {
        &insert.table
    } else {
        &insert.catalog_table
    };
    let Some(schema) = catalog.schema_catalog else {
        return Vec::new();
    };
    let Some(table) = strip_database_prefix(table, schema) else {
        return Vec::new();
    };
    match schema.resolve_constraint(&table, name) {
        ResolvedArbiter::Exact(index) => index
            .keys
            .iter()
            .filter_map(|key| plain_column(&key.expression))
            .collect(),
        ResolvedArbiter::Ambiguous | ResolvedArbiter::Unresolved => Vec::new(),
    }
}

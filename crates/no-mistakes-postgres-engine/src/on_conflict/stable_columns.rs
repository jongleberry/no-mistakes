//! Arbiter columns a conflict update can read from the target row.
use super::{constraint, generated, generated_catalog, temp_shadow, Catalog};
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
        // The lookup reads no temporary table: it would answer for the one hidden.
        SqlConflictArbiter::Constraint(_)
            if temp_shadow::shadowing_key(insert, path, catalog.schema).is_some() =>
        {
            return Vec::new()
        }
        SqlConflictArbiter::Constraint(name) => {
            let columns = constraint::columns(
                name,
                insert,
                path,
                catalog.schema,
                catalog.schema_catalog,
                catalog.replays,
            )
            .unwrap_or_default();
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
            catalog.replays,
        ),
        None => generated::arbiter_source_columns(
            insert,
            &resolved,
            path,
            catalog.schema,
            catalog.replays,
        ),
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

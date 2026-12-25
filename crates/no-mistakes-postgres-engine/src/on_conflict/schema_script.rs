//! Tells a schema script, which runs in migration order, from a query file.

use crate::catalog::decoded_parts;
use crate::types::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::migration_order::cmp_sql_rel;
use no_mistakes_postgres_sql::schema_state::SqlSchemaEventKind as Kind;
use no_mistakes_postgres_sql::schema_state::{SqlQualifiedName, SqlSchemaEvent};
use std::cmp::Ordering;
use std::path::Path;

/// Whether a file declares or alters something that outlives a session.
pub(super) fn changes_schema(file: &SqlSchemaFileFacts, declarations: &[&SqlSchemaEvent]) -> bool {
    let creates = file.table_events.iter().any(|event| {
        matches!(
            event,
            SqlTableSchemaEvent::Create {
                temporary: false,
                ..
            }
        )
    });
    creates
        || declarations.iter().any(|event| {
            let at = (event.line, event.position_column);
            let lasting = |table: &SqlQualifiedName| !temporary(file, table, at);
            match &event.kind {
                Kind::AlterTable { table, .. }
                | Kind::AddColumn { table, .. }
                | Kind::AddConstraint { table, .. }
                | Kind::OpaqueAlter { table, .. } => lasting(table),
                Kind::CreateIndex(index) => lasting(&index.table),
                // An index lives where its table does.
                Kind::RenameIndex(rename) => {
                    rename.name.schema.as_deref() != Some("pg_temp")
                        && !declarations.iter().any(|other| {
                            matches!(&other.kind, Kind::CreateIndex(index)
                                if index.name.as_ref().is_some_and(|name| name.name == rename.name.name)
                                    && temporary(file, &index.table, at))
                        })
                }
                _ => false,
            }
        })
}

/// Whether `table` names a temporary table that is live at `at` in this file.
fn temporary(file: &SqlSchemaFileFacts, table: &SqlQualifiedName, at: (usize, usize)) -> bool {
    match table.schema.as_deref() {
        Some("pg_temp") => return true,
        Some(_) => return false,
        None => {}
    }
    let named = |key: &str| decoded_parts(key).pop().as_deref() == Some(table.name.as_str());
    let mut live = false;
    for event in &file.table_events {
        if !event.precedes_write(at.0, at.1) {
            continue;
        }
        match event {
            SqlTableSchemaEvent::Create {
                temporary: true,
                relation_key,
                ..
            } if named(relation_key) => live = true,
            SqlTableSchemaEvent::Drop { relation_key, .. } if named(relation_key) => live = false,
            _ => {}
        }
    }
    live
}

pub(super) fn migration_order(left: &Path, right: &Path) -> Ordering {
    cmp_sql_rel(
        &RepoPath::slash_os_display(left),
        &RepoPath::slash_os_display(right),
    )
}

pub(super) fn is_temporary_create(event: &SqlTableSchemaEvent) -> bool {
    matches!(
        event,
        SqlTableSchemaEvent::Create {
            temporary: true,
            ..
        }
    )
}

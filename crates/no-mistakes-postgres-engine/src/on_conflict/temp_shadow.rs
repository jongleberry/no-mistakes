//! A temporary table hides a catalog table of the same name from the inserts that
//! follow it in the same SQL file.

use crate::types::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_suffix_key};
use no_mistakes_postgres_sql::schema_state::SqlSchemaEventKind as Kind;
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use std::path::Path;

/// The relation key of the temporary table `insert` writes, when one shadows it.
pub(super) fn shadowing_key(
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
) -> Option<String> {
    let target = if insert.catalog_table.is_empty() {
        &insert.table
    } else {
        &insert.catalog_table
    };
    let target = parse_relation_identity(target)?;
    let name = relation_suffix_key(&target);
    if target != name && target != format!("pg_temp.{name}") {
        return None;
    }
    let file = schema.iter().find(|file| file.path == insert_path)?;
    let at = (insert.line, insert.column);
    let mut shadow = None;
    for event in &file.table_events {
        if !event.precedes_write(at.0, at.1) {
            continue;
        }
        match event {
            SqlTableSchemaEvent::Create {
                temporary: true,
                on_commit_drop,
                relation_key,
                ..
            } if relation_suffix_key(relation_key) == name
                && (!*on_commit_drop || open_until(file, event.execution_position(), at)) =>
            {
                shadow = Some(relation_key.clone());
            }
            SqlTableSchemaEvent::Drop { relation_key, .. }
                if relation_suffix_key(relation_key) == name =>
            {
                shadow = None;
            }
            _ => {}
        }
    }
    let discarded = file.schema_events.iter().any(|event| {
        matches!(event.kind, Kind::DiscardSession | Kind::DiscardTemp { .. })
            && (event.line, event.position_column) < at
    });
    shadow.filter(|_| !discarded)
}

/// Whether one transaction is open from the `CREATE` through the insert.
fn open_until(file: &SqlSchemaFileFacts, created: (usize, usize), at: (usize, usize)) -> bool {
    let mut open = false;
    for event in &file.schema_events {
        let position = (event.line, event.position_column);
        match event.kind {
            Kind::BeginTransaction if position < created => open = true,
            Kind::CommitTransaction { .. } | Kind::RollbackTransaction { .. } if position < at => {
                open = false;
            }
            _ => {}
        }
    }
    open
}

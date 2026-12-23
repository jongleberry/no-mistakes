//! Schema states replayed for constraint lookups, shared by one rule application.

use crate::catalog::SchemaCatalog;
use crate::types::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use no_mistakes_postgres_sql::SchemaState;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// How many whole files a replay covers, and where it cuts the insert's own.
type Cut = (usize, Option<(PathBuf, usize)>);

#[derive(Default)]
pub struct ConstraintReplays {
    /// The selected files that the catalog replayed as migrations.
    migrations: BTreeSet<PathBuf>,
    states: Mutex<BTreeMap<Cut, Arc<Option<SchemaCatalog>>>>,
}

impl ConstraintReplays {
    pub fn new(catalog: Option<&SchemaCatalog>, schema: &[SqlSchemaFileFacts]) -> Self {
        let migrations = schema
            .iter()
            .filter(|file| {
                catalog.is_some_and(|catalog| {
                    catalog.replayed_file(&RepoPath::slash_os_display(&file.path))
                })
            })
            .map(|file| file.path.clone())
            .collect();
        Self {
            migrations,
            states: Default::default(),
        }
    }
}

/// A migration sees the files before it and its own statements above the
/// insert. A query, in application code or SQL, sees every selected file. Only
/// files with DDL take part, so inserts that see the same ones share a replay.
pub(super) fn replayed(
    replays: Option<&ConstraintReplays>,
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
) -> Arc<Option<SchemaCatalog>> {
    let ordered = schema.iter().any(|file| {
        file.path == insert_path
            && (replays.is_some_and(|replays| replays.migrations.contains(&file.path))
                || changes_schema(file))
    });
    let mut whole: Vec<&SqlSchemaFileFacts> = schema
        .iter()
        .filter(|file| contributes(file))
        .filter(|file| !ordered || file.path.as_path() < insert_path)
        .collect();
    whole.sort_by(|left, right| left.path.cmp(&right.path));
    let mut cut = None;
    if let Some(own) = schema
        .iter()
        .find(|file| ordered && file.path == insert_path && contributes(file))
    {
        let total = declarations(own).count();
        let kept = declarations(own)
            .filter(|event| (event.line, event.position_column) < (insert.line, insert.column))
            .count();
        if kept == total {
            whole.push(own);
        } else if kept > 0 || !own.ddl_facts().unanalyzable_statements.is_empty() {
            cut = Some((own, kept));
        }
    }
    let Some(replays) = replays else {
        return Arc::new(project(&whole, cut.map(|(own, _)| own), insert));
    };
    let key = (whole.len(), cut.map(|(own, kept)| (own.path.clone(), kept)));
    replays
        .states
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(key)
        .or_insert_with(|| Arc::new(project(&whole, cut.map(|(own, _)| own), insert)))
        .clone()
}

/// The events that can change what a constraint names. Any DML records an
/// opaque type inventory, which only affects how later types resolve.
fn declarations(file: &SqlSchemaFileFacts) -> impl Iterator<Item = &SqlSchemaEvent> {
    file.ddl_facts()
        .schema_events
        .iter()
        .filter(|event| !matches!(event.kind, SqlSchemaEventKind::OpaqueTypeInventory))
}

/// Whether a file is a schema script: it declares or alters something that
/// outlives a session.
fn changes_schema(file: &SqlSchemaFileFacts) -> bool {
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
        || declarations(file).any(|event| {
            matches!(
                event.kind,
                SqlSchemaEventKind::AlterTable { .. }
                    | SqlSchemaEventKind::AddColumn { .. }
                    | SqlSchemaEventKind::AddConstraint { .. }
                    | SqlSchemaEventKind::CreateIndex(_)
                    | SqlSchemaEventKind::RenameIndex(_)
                    | SqlSchemaEventKind::OpaqueAlter { .. }
            )
        })
}

fn contributes(file: &SqlSchemaFileFacts) -> bool {
    declarations(file).next().is_some() || !file.ddl_facts().unanalyzable_statements.is_empty()
}

fn project(
    whole: &[&SqlSchemaFileFacts],
    cut: Option<&SqlSchemaFileFacts>,
    insert: &SqlInsertFact,
) -> Option<SchemaCatalog> {
    // Only the file cut part-way is copied.
    let cut = cut.map(|file| {
        let mut file = file.clone();
        let above = |facts: &mut SqlSchemaFileFacts| {
            facts
                .schema_events
                .retain(|event| (event.line, event.position_column) < (insert.line, insert.column));
        };
        above(&mut file);
        if let Some(ddl) = &mut file.ddl_projection {
            above(ddl);
        }
        file
    });
    let files: Vec<&SqlSchemaFileFacts> = whole.iter().copied().chain(cut.as_ref()).collect();
    let names: Vec<String> = files
        .iter()
        .map(|file| RepoPath::slash_os_display(&file.path))
        .collect();
    let inputs: Vec<_> = names
        .iter()
        .map(String::as_str)
        .zip(files.iter().copied())
        .collect();
    let state = SchemaState::from_named_files(&inputs);
    crate::catalog::supplement::static_projection(&state, None).ok()
}

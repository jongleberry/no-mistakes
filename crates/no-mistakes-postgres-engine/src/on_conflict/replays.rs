//! Schema states replayed for constraint lookups, shared by one rule application.

use super::schema_script::changes_schema;
use crate::catalog::SchemaCatalog;
use crate::types::SqlSchemaFileFacts;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::migration_order::{cmp_sql_rel, sort_sql_files};
use no_mistakes_postgres_sql::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use no_mistakes_postgres_sql::SchemaState;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The whole files a replay covers, and where it cuts the insert's own. Their number is
/// not enough: in a circle of names, two inserts can each see one file, but not the same.
type Cut = (Vec<String>, Option<(PathBuf, usize)>);

#[derive(Default)]
pub struct ConstraintReplays {
    /// Whether the inserts come from a file the catalog replayed as a migration.
    history: bool,
    /// The configured `postgresCatalog.schema`.
    declared_schema: Option<String>,
    states: Arc<Mutex<BTreeMap<Cut, Arc<Option<SchemaCatalog>>>>>,
}

impl ConstraintReplays {
    pub fn new(catalog: Option<&SchemaCatalog>) -> Self {
        Self {
            declared_schema: catalog
                .and_then(SchemaCatalog::declared_schema)
                .map(str::to_owned),
            ..Default::default()
        }
    }

    /// The replayed catalog states its schema. Without one, the configured
    /// schema applies.
    pub fn or_declared_schema(mut self, schema: Option<&str>) -> Self {
        self.declared_schema = self.declared_schema.or(schema.map(str::to_owned));
        self
    }

    /// The same replays, asked for by a replayed migration.
    pub fn for_history(&self) -> Self {
        Self {
            history: true,
            declared_schema: self.declared_schema.clone(),
            states: self.states.clone(),
        }
    }

    pub(super) fn declared_schema(&self) -> Option<&str> {
        self.declared_schema.as_deref()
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
            && (replays.is_some_and(|replays| replays.history)
                || changes_schema(file, &declarations(file).collect::<Vec<_>>()))
    });
    // Migration order, as the catalog replays it: `V2` comes before `V10`.
    let own_name = RepoPath::slash_os_display(insert_path);
    let mut named: Vec<(String, &SqlSchemaFileFacts)> = schema
        .iter()
        .filter(|file| contributes(file))
        .map(|file| (RepoPath::slash_os_display(&file.path), file))
        .filter(|(name, _)| !ordered || cmp_sql_rel(name, &own_name).is_lt())
        .collect();
    sort_sql_files(&mut named, |(name, _)| name.clone());
    let (mut names, mut whole): (Vec<_>, Vec<_>) = named.into_iter().unzip();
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
            names.push(own_name);
            whole.push(own);
        } else if kept > 0 || !own.ddl_facts().unanalyzable_statements.is_empty() {
            cut = Some((own, kept));
        }
    }
    let Some(replays) = replays else {
        return Arc::new(project(&whole, cut.map(|(own, _)| own), insert));
    };
    let key = (names, cut.map(|(own, kept)| (own.path.clone(), kept)));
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

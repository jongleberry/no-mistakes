use no_mistakes_postgres_engine::generated_replay::{self as replay, Identity, Relation};
use no_mistakes_postgres_engine::{SqlColumnMetadata, SqlSchemaFileFacts};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

mod events;
mod ops;
mod tables;
pub(super) mod views;
use events::apply_file;
pub(crate) use tables::{LiveTables, UnresolvedAdd};
pub(in super::super) use views::{count_preceding as preceding_view_events, has_view_events};

pub(super) struct Creation<'a> {
    pub(super) if_not_exists: bool,
    pub(super) temporary: bool,
    pub(super) on_commit_drop: bool,
    pub(super) complete: bool,
    pub(super) namespace: &'a no_mistakes_postgres_sql::types::SqlCreationNamespace,
}

#[cfg(test)]
mod tests;

#[derive(Clone)]
pub(crate) struct LiveColumn<'a> {
    pub(super) name: &'a str,
    pub(super) generated: bool,
    pub(super) generated_after_guard: Option<bool>,
    pub(super) generated_sources: Cow<'a, [String]>,
}

impl<'a> From<&'a SqlColumnMetadata> for LiveColumn<'a> {
    fn from(column: &'a SqlColumnMetadata) -> Self {
        Self {
            name: &column.name,
            generated: column.is_generated,
            generated_after_guard: None,
            generated_sources: Cow::Borrowed(&column.generated_source_columns),
        }
    }
}

#[derive(Clone)]
pub(crate) struct LiveTable<'a> {
    pub(super) name: &'a str,
    pub(super) columns: Vec<LiveColumn<'a>>,
    pub(in super::super) guarded_drop: bool,
    pub(super) complete: bool,
    pub(super) ordered: bool,
    pub(super) catalog_order: Option<Arc<BTreeMap<&'a str, usize>>>,
    // Before these drops replay, a guarded re-add can leave the old column's
    // generated status unknown without supplying its definition or position.
    pub(super) unreplayed_drops: BTreeMap<&'a str, bool>,
    pub(super) temporary: bool,
    pub(in super::super) identity: Identity,
    pub(in super::super) possibly_dropped: bool,
    pub(in super::super) creation_uncertain: bool,
}

impl Relation for LiveTable<'_> {
    const RESOLVE_UNIQUE_SCHEMA: bool = true;

    fn definitely_present(&self) -> bool {
        !self.possibly_dropped && !self.creation_uncertain
    }

    fn identity(&self) -> &Identity {
        &self.identity
    }
    fn identity_mut(&mut self) -> &mut Identity {
        &mut self.identity
    }
}

impl LiveTable<'_> {
    pub(crate) fn is_complete(&self) -> bool {
        !self.creation_uncertain
            && self.complete
            && self.guards_applied()
            && self.unreplayed_drops.is_empty()
    }

    pub(super) fn has_known_order(&self) -> bool {
        !self.creation_uncertain
            && self.ordered
            && self.guards_applied()
            && self.unreplayed_drops.is_empty()
    }

    pub(super) fn guards_applied(&self) -> bool {
        self.columns
            .iter()
            .all(|column| column.generated_after_guard.is_none())
    }
}

pub(crate) fn live_tables<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    baseline: &LiveTables<'a>,
) -> LiveTables<'a> {
    replay(schema, None, baseline.clone())
}

/// Catalog state when `line` of `path` executes: earlier files plus that file's
/// earlier statements. Used for migration writes that precede later DDL.
pub(crate) fn tables_before<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    path: &Path,
    line: usize,
    column: usize,
    baseline: &LiveTables<'a>,
) -> LiveTables<'a> {
    replay(schema, Some((path, line, column)), baseline.clone())
}

fn replay<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    cutoff: Option<(&Path, usize, usize)>,
    mut tables: LiveTables<'a>,
) -> LiveTables<'a> {
    for file in ordered_schema(schema) {
        let target = cutoff.filter(|(path, _, _)| file.path == *path);
        apply_file(
            &mut tables,
            file,
            target.map(|(_, line, column)| (line, column)),
        );
        if target.is_some() {
            break;
        }
    }
    tables
}

pub(super) fn ordered_schema<'a>(schema: &[&'a SqlSchemaFileFacts]) -> Vec<&'a SqlSchemaFileFacts> {
    let mut ordered = schema.to_vec();
    ordered.sort_by(|left, right| {
        no_mistakes_postgres_sql::migration_order::cmp_sql_rel(
            &no_mistakes_invocation::RepoPath::slash_portable_cow(&left.path),
            &no_mistakes_invocation::RepoPath::slash_portable_cow(&right.path),
        )
    });
    ordered
}

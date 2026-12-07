use crate::codebase::postgres::SqlSchemaFileFacts;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

mod events;
mod ops;
mod tables;
use events::apply_file;
pub(crate) use tables::LiveTables;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[derive(Clone)]
pub(crate) struct LiveColumn<'a> {
    pub(super) name: &'a str,
    pub(super) generated: bool,
    pub(super) generated_after_guard: Option<bool>,
    pub(super) generated_sources: Cow<'a, [String]>,
}

#[derive(Clone)]
pub(crate) struct LiveTable<'a> {
    pub(super) name: &'a str,
    pub(super) columns: Vec<LiveColumn<'a>>,
    pub(super) complete: bool,
    pub(super) ordered: bool,
    pub(super) catalog_order: Option<Arc<BTreeMap<&'a str, usize>>>,
    pub(super) unreplayed_drops: BTreeSet<String>,
    pub(super) temporary: bool,
    pub(super) can_qualify: bool,
    pub(in super::super) creation_uncertain: bool,
    pub(in super::super) visible_by_bare: bool,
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
        crate::codebase::postgres::cmp_sql_rel(
            &left.path.to_string_lossy().replace('\\', "/"),
            &right.path.to_string_lossy().replace('\\', "/"),
        )
    });
    ordered
}

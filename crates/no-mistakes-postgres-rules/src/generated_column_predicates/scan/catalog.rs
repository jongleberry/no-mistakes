use super::super::ExtraGeneratedColumn;
use no_mistakes_postgres_engine::SqlColumnMetadata;

use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

mod live;
pub use live::applied_moves;
pub(super) use live::LiveEntry;
mod tracked;
pub(super) use live::{
    has_tracked_temporary_tables, replay_schema, snapshot_tables, TemporaryCursor,
};
pub(super) use tracked::tracked_columns;

#[derive(Clone)]
pub(super) struct Tracked {
    pub(super) table: String,
    pub(super) identity: String,
    pub(super) unique_owner: Option<String>,
    pub(super) column: String,
    pub(super) source: String,
    pub(super) function: Option<String>,
}

impl Tracked {
    pub(super) fn matches_table(&self, table: &str) -> bool {
        self.identity == table || self.unique_owner.as_deref() == Some(table)
    }
}

// Historical prefixes and statement overlays share unchanged column metadata.
type Columns = std::sync::Arc<BTreeMap<String, SqlColumnMetadata>>;

pub(super) struct LiveTable {
    display: String,
    columns: Columns,
    created_unqualified: bool,
}

impl std::ops::Deref for LiveTable {
    type Target = BTreeMap<String, SqlColumnMetadata>;

    fn deref(&self) -> &Self::Target {
        &self.columns
    }
}

pub(super) type LiveColumns = BTreeMap<String, LiveTable>;

#[derive(Clone, Default)]
pub(super) struct ColumnIndex {
    pub(super) columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) bare_aliases: BTreeMap<String, String>,
    pub(super) external_relations: BTreeSet<String>,
    pub(super) live_permanent: Option<BTreeSet<String>>,
}

impl ColumnIndex {
    pub(super) fn with_external_relations(mut self, tracked: &[Tracked]) -> Self {
        self.external_relations = tracked
            .iter()
            .filter(|item| item.function.is_none())
            .map(|item| item.identity.clone())
            .collect();
        self
    }

    pub(super) fn resolve<'a>(&'a self, table: &'a str) -> &'a str {
        self.bare_aliases.get(table).map_or(table, String::as_str)
    }
}

pub(super) fn column_index(live: &LiveColumns) -> ColumnIndex {
    use no_mistakes_postgres_sql::idents::relation_suffix_key;
    let mut counts = BTreeMap::new();
    for identity in live.keys() {
        *counts.entry(relation_suffix_key(identity)).or_insert(0) += 1;
    }
    ColumnIndex {
        columns: live
            .iter()
            .map(|(table, columns)| (table.clone(), columns.columns.keys().cloned().collect()))
            .collect(),
        external_relations: BTreeSet::new(),
        live_permanent: None,
        bare_aliases: live
            .iter()
            .filter_map(|(identity, table)| {
                let suffix = relation_suffix_key(identity);
                (suffix != identity && table.created_unqualified && counts[suffix] == 1)
                    .then(|| (suffix.to_owned(), identity.clone()))
            })
            .collect(),
    }
}

pub(super) fn stale_extras(
    live: &LiveColumns,
    extras: &[ExtraGeneratedColumn],
    emit: impl Fn(usize, String, String, String) -> RuleFinding,
) -> Vec<RuleFinding> {
    extras
        .iter()
        .enumerate()
        .filter(|(_, extra)| {
            live.get(extra.table.trim())
                .or_else(|| {
                    live.values()
                        .find(|table| table.display == extra.table.trim())
                })
                .and_then(|columns| columns.get(extra.column.trim()))
                .is_some_and(|column| column.is_generated)
        })
        .map(|(index, extra)| {
            emit(
                index,
                format!(
                    "stale postgres-generated-column-predicates extraGeneratedColumns entry: {}.{}; the catalog already lists the column as generated, so remove the entry",
                    extra.table.trim(),
                    extra.column.trim()
                ),
                format!("{}.{}", extra.table.trim(), extra.column.trim()),
                extra.column.trim().to_string(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod ownership_tests;

#[cfg(test)]
mod namespace_tests;

pub(super) fn unhandled_failures<'a>(
    file: &'a no_mistakes_postgres_engine::SqlStatementFileFacts,
    moves: Option<&'a BTreeSet<(usize, usize)>>,
) -> impl Iterator<Item = (super::SqlFactSite, usize)> + 'a {
    file.parse_failure_sites().filter(move |(site, _)| {
        let super::SqlFactSite::ParseFailure(index) = site else {
            return true;
        };
        let failure = &file.parse_failures[*index];
        !moves.is_some_and(|sites| sites.contains(&(failure.line, failure.column)))
    })
}

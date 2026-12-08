use super::super::{ExtraGeneratedColumn, RULE_ID};
use crate::codebase::postgres::SqlColumnMetadata;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

mod live;
mod tracked;
pub(super) use live::{
    has_temporary_tables, has_tracked_temporary_tables, live_columns_and_temp_prefixes,
    TemporaryCursor,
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

pub(super) struct LiveTable {
    display: String,
    columns: BTreeMap<String, SqlColumnMetadata>,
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
    use crate::codebase::postgres::idents::relation_suffix_key;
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
    anchor: &ConfigAnchor,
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
            anchor.emit(
                RULE_ID,
                anchor.option_item_line("extraGeneratedColumns", index),
                format!(
                    "stale postgres-generated-column-predicates extraGeneratedColumns entry: {}.{}",
                    extra.table.trim(),
                    extra.column.trim()
                ),
                Some(format!("{}.{}", extra.table.trim(), extra.column.trim())),
                Some(extra.column.trim().to_string()),
            )
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

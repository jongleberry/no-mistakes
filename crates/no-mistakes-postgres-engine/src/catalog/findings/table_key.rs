use super::CatalogObjectRef;
use crate::catalog::{names::normalize_table_name, SchemaCatalog};
use crate::fx::{FxHashMap, FxHashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TableKey(String);

impl TableKey {
    pub(super) fn parse(object: &str) -> Option<Self> {
        object.strip_prefix("table:")?;
        Self::from_object(&object.parse().ok()?)
    }

    pub(super) fn from_object(object: &CatalogObjectRef) -> Option<Self> {
        let CatalogObjectRef::Table(table) = object else {
            return None;
        };
        Some(Self(normalize_table_name(table)))
    }
}

pub(super) fn matches_column(entry: &str, table: &str, column: &str) -> bool {
    entry
        .strip_prefix("column:")
        .and_then(|entry| entry.strip_suffix(column))
        .and_then(|prefix| prefix.strip_suffix('.'))
        .is_some_and(|prefix| normalize_table_name(prefix) == normalize_table_name(table))
}

pub(super) fn ambiguous_columns<'a>(
    selectors: impl Iterator<Item = &'a str>,
    catalog: &SchemaCatalog,
) -> Vec<bool> {
    let mut columns = FxHashMap::<String, FxHashSet<&str>>::default();
    for table in catalog.tables() {
        columns
            .entry(normalize_table_name(&table.name))
            .or_default()
            .extend(table.columns.iter().map(|column| column.name.as_str()));
    }
    selectors
        .map(|selector| {
            let Some(selector) = selector.strip_prefix("column:") else {
                return false;
            };
            selector
                .match_indices('.')
                .filter(|(dot, _)| {
                    let (table, column) = selector.split_at(*dot);
                    columns
                        .get(&normalize_table_name(table))
                        .is_some_and(|names| names.contains(&column[1..]))
                })
                .nth(1)
                .is_some()
        })
        .collect()
}

use super::CatalogObjectRef;
use crate::catalog::names::normalize_table_name;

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

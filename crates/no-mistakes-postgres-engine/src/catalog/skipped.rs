use super::names::normalize_table_name;
use std::collections::{BTreeMap, BTreeSet};

/// Foreign key constraint omitted from the catalog by `CatalogTreatment::Skip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedForeignKey {
    pub columns: Vec<String>,
    pub referenced_table: String,
    pub referenced_columns: Vec<String>,
}

/// Objects or derived properties omitted by `CatalogTreatment::Skip` conflict resolution.
#[derive(Debug, Default, Clone)]
pub struct SkippedCatalogObjects {
    pub(super) tables: BTreeSet<String>,
    pub(super) columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_primary_keys: BTreeSet<String>,
    pub(super) dropped_primary_key_columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_foreign_key_columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_foreign_keys: BTreeMap<String, Vec<DroppedForeignKey>>,
    pub(super) dropped_check_columns: BTreeMap<String, BTreeSet<String>>,
    pub(super) dropped_all_checks: BTreeSet<String>,
    pub(super) dropped_partitions: BTreeSet<String>,
}

impl SkippedCatalogObjects {
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty() && self.columns.is_empty()
    }

    pub fn has_column(&self, table: &str, column: &str) -> bool {
        self.columns(table)
            .is_some_and(|columns| columns.contains(column))
    }

    pub fn columns(&self, table: &str) -> Option<&BTreeSet<String>> {
        self.columns.get(&normalize_table_name(table))
    }

    pub fn dropped_primary_key(&self, table: &str) -> bool {
        self.dropped_primary_keys
            .contains(&normalize_table_name(table))
    }

    pub fn dropped_primary_key_column(&self, table: &str, column: &str) -> bool {
        self.dropped_primary_key_columns
            .get(&normalize_table_name(table))
            .is_some_and(|columns| columns.contains(column))
    }

    pub fn dropped_foreign_key(&self, table: &str, column: &str) -> bool {
        self.dropped_foreign_key_columns
            .get(&normalize_table_name(table))
            .is_some_and(|columns| columns.contains(column))
    }

    pub fn dropped_foreign_keys(&self, table: &str) -> &[DroppedForeignKey] {
        self.dropped_foreign_keys
            .get(&normalize_table_name(table))
            .map_or(&[], Vec::as_slice)
    }

    pub fn dropped_check_for_column(&self, table: &str, column: &str) -> bool {
        let key = normalize_table_name(table);
        self.dropped_all_checks.contains(&key)
            || self
                .dropped_check_columns
                .get(&key)
                .is_some_and(|columns| columns.contains(column))
    }

    pub fn dropped_partition(&self, table: &str) -> bool {
        self.dropped_partitions
            .contains(&normalize_table_name(table))
    }
}

impl super::SchemaCatalog {
    pub fn has_skipped_table(&self, name: &str) -> bool {
        if self.skipped.tables.is_empty() {
            return false;
        }
        let (qualifier, bare) = super::names::split_name(name);
        if qualifier.is_none() && self.relation(name).is_some() {
            return false;
        }
        self.skipped.tables.iter().any(|key| {
            let (key_schema, key_bare) = super::names::split_key(key);
            key_bare == bare
                && match qualifier.as_deref() {
                    Some(q) => key_schema.as_deref().or(self.schema.as_deref()) == Some(q),
                    None => true,
                }
        })
    }
}

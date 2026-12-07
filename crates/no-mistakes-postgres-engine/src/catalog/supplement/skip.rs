mod exprs;

use super::CatalogConflict;
use crate::catalog::names::{decoded_parts, normalize_table_name};
use crate::catalog::skipped::SkippedCatalogObjects;
use crate::catalog::snapshot::{Snapshot, SnapshotTable};
use no_mistakes_postgres_sql::SchemaCoverageCategory;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in super::super) struct SkippedObjects {
    tables: BTreeSet<String>,
    columns: BTreeMap<String, BTreeSet<String>>,
}

impl SkippedObjects {
    pub(in super::super) fn from_tables(tables: BTreeSet<String>) -> Self {
        Self {
            tables,
            columns: BTreeMap::new(),
        }
    }

    pub(in super::super) fn contains_table(&self, key: &str) -> bool {
        self.tables.contains(key)
    }

    pub(in super::super) fn record(&mut self, key: &str, conflicts: &[CatalogConflict]) {
        let mut columns = BTreeSet::new();
        for conflict in conflicts {
            let Some(name) = column_name(conflict) else {
                self.tables.insert(key.to_string());
                return;
            };
            columns.insert(name);
        }
        self.columns.insert(key.to_string(), columns);
    }

    pub(in super::super) fn apply(&self, snapshot: &mut Snapshot) -> SkippedCatalogObjects {
        let mut skipped = SkippedCatalogObjects::default();
        if self.tables.is_empty() && self.columns.is_empty() {
            return skipped;
        }
        for key in &self.tables {
            skipped.tables.insert(normalize_table_name(key));
            snapshot.tables.remove(key);
            snapshot.views.remove(key);
        }
        for (key, table) in &mut snapshot.tables {
            let norm_key = normalize_table_name(key);
            if let Some(columns) = self.columns.get(key) {
                remove_columns(&norm_key, table, columns, &mut skipped);
            }
            let dropped_fks = skipped
                .dropped_foreign_key_columns
                .entry(norm_key.clone())
                .or_default();
            table.foreign_keys.retain(|_, foreign_key| {
                let keep =
                    !self.tables.contains(&foreign_key.referenced_table)
                        && !self.columns.get(&foreign_key.referenced_table).is_some_and(
                            |columns| intersects(columns, &foreign_key.referenced_columns),
                        );
                if !keep {
                    dropped_fks.extend(foreign_key.columns.iter().cloned());
                }
                keep
            });
            if dropped_fks.is_empty() {
                skipped.dropped_foreign_key_columns.remove(&norm_key);
            }
        }
        skipped
    }
}

fn column_name(conflict: &CatalogConflict) -> Option<String> {
    if conflict.category != Some(SchemaCoverageCategory::Columns) {
        return None;
    }
    let name = conflict
        .object
        .strip_prefix("column:")?
        .strip_prefix(&conflict.relation)?
        .strip_prefix('.')?;
    decoded_parts(name).pop()
}

fn remove_columns(
    norm_key: &str,
    table: &mut SnapshotTable,
    columns: &BTreeSet<String>,
    skipped: &mut SkippedCatalogObjects,
) {
    skipped
        .columns
        .entry(norm_key.to_string())
        .or_default()
        .extend(columns.iter().cloned());
    if let Some(inventory) = &mut table.columns {
        inventory.retain(|name, _| !columns.contains(name));
    }
    table.indexes.retain(|_, index| {
        index.predicate.is_none()
            && index.keys.iter().all(|key| {
                key.column
                    .as_ref()
                    .is_some_and(|name| !columns.contains(name))
            })
            && !intersects(columns, &index.include_columns)
    });
    if !table.indexes.values().any(|index| index.primary) {
        if let Some(primary_key) = table.primary_key.take() {
            skipped.dropped_primary_keys.insert(norm_key.to_string());
            let dropped_pk_cols = skipped
                .dropped_primary_key_columns
                .entry(norm_key.to_string())
                .or_default();
            for column in primary_key.columns {
                if !columns.contains(&column) {
                    dropped_pk_cols.insert(column);
                }
            }
        }
    }
    table.unique_constraints.retain(|_, key| {
        !key.columns.iter().any(|name| {
            decoded_parts(name)
                .last()
                .is_some_and(|name| columns.contains(name))
        })
    });
    let dropped_fks = skipped
        .dropped_foreign_key_columns
        .entry(norm_key.to_string())
        .or_default();
    table.foreign_keys.retain(|_, key| {
        let keep = !intersects(columns, &key.columns);
        if !keep {
            for col in &key.columns {
                if !columns.contains(col) {
                    dropped_fks.insert(col.clone());
                }
            }
        }
        keep
    });
    let dropped_checks = skipped
        .dropped_check_columns
        .entry(norm_key.to_string())
        .or_default();
    table.check_constraints.retain(|_, check| {
        let Some(referenced) = exprs::check_referenced_columns(&check.definition) else {
            skipped.dropped_all_checks.insert(norm_key.to_string());
            return false;
        };
        if referenced.iter().any(|col| columns.contains(col)) {
            for col in referenced {
                if !columns.contains(&col) {
                    dropped_checks.insert(col);
                }
            }
            return false;
        }
        true
    });
    if dropped_checks.is_empty() {
        skipped.dropped_check_columns.remove(norm_key);
    }
    if table
        .physical_partition
        .as_ref()
        .is_some_and(|partition| exprs::partition_references_skipped(partition, columns))
    {
        table.physical_partition = None;
        skipped.dropped_partitions.insert(norm_key.to_string());
    }
}

fn intersects(columns: &BTreeSet<String>, candidates: &[String]) -> bool {
    candidates.iter().any(|name| columns.contains(name))
}

use super::{intersects, CatalogConflict};
use crate::catalog::names::decoded_parts;
use crate::catalog::skipped::{DroppedForeignKey, SkippedCatalogObjects};
use crate::catalog::snapshot::SnapshotTable;
use no_mistakes_postgres_sql::SchemaCoverageCategory;
use std::collections::BTreeSet;

pub(super) fn column_name(conflict: &CatalogConflict) -> Option<String> {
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

pub(super) fn remove_columns(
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
        if index.predicate.is_some()
            || !index.keys.iter().all(|key| {
                key.column
                    .as_ref()
                    .is_some_and(|name| !columns.contains(name))
            })
        {
            return false;
        }
        if !intersects(columns, &index.include_columns) {
            return true;
        }
        if index.primary {
            index.include_columns.retain(|name| !columns.contains(name));
            return true;
        }
        false
    });
    if table
        .primary_key
        .as_ref()
        .is_some_and(|pk| intersects(columns, &pk.columns))
    {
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
            skipped
                .dropped_foreign_keys
                .entry(norm_key.to_string())
                .or_default()
                .push(DroppedForeignKey {
                    columns: key.columns.clone(),
                    referenced_table: key.referenced_table.clone(),
                    referenced_columns: key.referenced_columns.clone(),
                });
        }
        keep
    });
    let dropped_checks = skipped
        .dropped_check_columns
        .entry(norm_key.to_string())
        .or_default();
    table.check_constraints.retain(|_, check| {
        let Some(referenced) = super::exprs::check_referenced_columns(&check.definition) else {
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
        .is_some_and(|partition| super::exprs::partition_references_skipped(partition, columns))
    {
        table.physical_partition = None;
        skipped.dropped_partitions.insert(norm_key.to_string());
    }
}

use super::CatalogConflict;
use crate::catalog::names::decoded_parts;
use crate::catalog::snapshot::{Snapshot, SnapshotTable};
use crate::catalog::CatalogCoverage;
use no_mistakes_postgres_sql::SchemaCoverageCategory;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct SkippedObjects {
    tables: BTreeSet<String>,
    columns: BTreeMap<String, BTreeSet<String>>,
}

impl SkippedObjects {
    pub(super) fn record(&mut self, key: &str, conflicts: &[CatalogConflict]) {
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

    pub(super) fn apply(&self, snapshot: &mut Snapshot) {
        if self.tables.is_empty() && self.columns.is_empty() {
            return;
        }
        snapshot.coverage = CatalogCoverage::Partial;
        for key in &self.tables {
            snapshot.tables.remove(key);
            snapshot.views.remove(key);
        }
        for (key, table) in &mut snapshot.tables {
            if let Some(columns) = self.columns.get(key) {
                remove_columns(table, columns);
            }
            table.foreign_keys.retain(|_, foreign_key| {
                !self.tables.contains(&foreign_key.referenced_table)
                    && !self
                        .columns
                        .get(&foreign_key.referenced_table)
                        .is_some_and(|columns| intersects(columns, &foreign_key.referenced_columns))
            });
        }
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

fn remove_columns(table: &mut SnapshotTable, columns: &BTreeSet<String>) {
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
        table.primary_key = None;
    }
    table.unique_constraints.retain(|_, key| {
        !key.columns.iter().any(|name| {
            decoded_parts(name)
                .last()
                .is_some_and(|name| columns.contains(name))
        })
    });
    table
        .foreign_keys
        .retain(|_, key| !intersects(columns, &key.columns));
    // Expressions and predicates can reference a disputed column without a plain column key.
    table.check_constraints.clear();
    table.physical_partition = None;
}

fn intersects(columns: &BTreeSet<String>, candidates: &[String]) -> bool {
    candidates.iter().any(|name| columns.contains(name))
}

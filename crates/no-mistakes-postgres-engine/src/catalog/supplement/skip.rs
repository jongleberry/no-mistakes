mod columns;
mod exprs;

use super::CatalogConflict;
use crate::catalog::names::{normalize_table_name, split_key};
use crate::catalog::skipped::SkippedCatalogObjects;
use crate::catalog::snapshot::Snapshot;
use columns::{column_name, remove_columns};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in super::super) struct SkippedObjects {
    tables: BTreeSet<String>,
    columns: BTreeMap<String, BTreeSet<String>>,
    views: BTreeSet<String>,
    functions: BTreeSet<String>,
    enums: BTreeSet<String>,
}

impl SkippedObjects {
    pub(in super::super) fn from_tables(tables: BTreeSet<String>) -> Self {
        Self {
            tables,
            columns: BTreeMap::new(),
            views: BTreeSet::new(),
            functions: BTreeSet::new(),
            enums: BTreeSet::new(),
        }
    }

    pub(in super::super) fn contains_table(&self, key: &str) -> bool {
        self.tables.contains(key)
    }

    pub(in super::super) fn contains_relation(&self, key: &str) -> bool {
        self.tables.contains(key) || self.views.contains(key)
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

    pub(in super::super) fn record_object(&mut self, kind: &str, key: &str) {
        match kind {
            "views" => self.views.insert(key.to_string()),
            "functions" => self.functions.insert(key.to_string()),
            "enums" => self.enums.insert(key.to_string()),
            _ => false,
        };
    }

    pub(in super::super) fn apply(&self, snapshot: &mut Snapshot) -> SkippedCatalogObjects {
        self.apply_with_local_table_omissions(snapshot, &BTreeSet::new())
    }

    pub(in super::super) fn apply_with_local_table_omissions(
        &self,
        snapshot: &mut Snapshot,
        local_tables: &BTreeSet<String>,
    ) -> SkippedCatalogObjects {
        let mut skipped = SkippedCatalogObjects::default();
        if self.tables.is_empty()
            && local_tables.is_empty()
            && self.columns.is_empty()
            && self.views.is_empty()
            && self.functions.is_empty()
            && self.enums.is_empty()
        {
            return skipped;
        }
        for key in &self.tables {
            skipped.tables.insert(normalize_table_name(key));
            snapshot.tables.remove(key);
            snapshot.views.remove(key);
        }
        for key in &self.views {
            skipped.views.insert(key.clone());
            snapshot.views.remove(key);
        }
        for key in &self.functions {
            skipped.functions.insert(key.clone());
            snapshot.functions.remove(key);
        }
        for key in &self.enums {
            skipped.enums.insert(key.clone());
            snapshot.enums.remove(key);
        }
        let schema = snapshot.schema.as_deref();
        let mut skipped_tables: BTreeSet<_> = self
            .tables
            .iter()
            .map(|key| relation_id(key, schema))
            .collect();
        loop {
            let children: Vec<_> = snapshot
                .tables
                .iter()
                .filter(|(_, table)| {
                    table
                        .partition_of
                        .as_deref()
                        .is_some_and(|parent| skipped_tables.contains(&relation_id(parent, schema)))
                })
                .map(|(key, _)| key.clone())
                .collect();
            if children.is_empty() {
                break;
            }
            for child in children {
                skipped_tables.insert(relation_id(&child, schema));
                skipped.tables.insert(normalize_table_name(&child));
                snapshot.tables.remove(&child);
            }
        }
        // The partition walk must first see every descendant of a broader omission.
        for key in local_tables {
            let name = normalize_table_name(key);
            if snapshot.tables.contains_key(key) {
                skipped.proof_only_tables.insert(name.clone());
            }
            skipped.tables.insert(name);
        }
        let skipped_columns: BTreeMap<_, _> = self
            .columns
            .iter()
            .map(|(key, columns)| (relation_id(key, schema), columns))
            .collect();
        for (key, table) in &mut snapshot.tables {
            let norm_key = normalize_table_name(key);
            if let Some(columns) = self.columns.get(key) {
                remove_columns(&norm_key, table, columns, &mut skipped);
            }
            table
                .inherited_from
                .retain(|parent| !skipped_tables.contains(&relation_id(parent, schema)));
            let dropped_fks = skipped
                .dropped_foreign_key_columns
                .entry(norm_key.clone())
                .or_default();
            table.foreign_keys.retain(|_, foreign_key| {
                let target = relation_id(&foreign_key.referenced_table, schema);
                let keep = !skipped_tables.contains(&target)
                    && !skipped_columns.get(&target).is_some_and(|columns| {
                        intersects(columns, &foreign_key.referenced_columns)
                    });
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

fn relation_id(name: &str, schema: Option<&str>) -> (Option<String>, String) {
    let (qualifier, bare) = split_key(name);
    (qualifier.or_else(|| schema.map(str::to_owned)), bare)
}

pub(super) fn intersects(columns: &BTreeSet<String>, candidates: &[String]) -> bool {
    candidates.iter().any(|name| columns.contains(name))
}

#[cfg(test)]
mod tests;

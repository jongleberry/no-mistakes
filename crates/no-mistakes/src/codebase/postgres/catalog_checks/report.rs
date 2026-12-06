use crate::config::v2::schema::{CatalogConflictAllowance, CatalogConflicts};
use anyhow::{ensure, Result};
use no_mistakes_postgres_engine::catalog::supplement::CatalogConflict;
use no_mistakes_postgres_engine::{canonical_key, CatalogObjectRef};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Reports {
    allowances: BTreeMap<String, (String, String)>,
    used: BTreeSet<String>,
    pub(super) warnings: BTreeSet<String>,
    pub(super) errors: BTreeSet<String>,
}

impl Reports {
    pub(super) fn new(entries: &[CatalogConflictAllowance]) -> Result<Self> {
        let mut allowances = BTreeMap::new();
        for entry in entries {
            ensure!(
                entry.object.parse::<CatalogObjectRef>().is_ok() && !entry.reason.trim().is_empty(),
                "postgresCatalog.allow requires a PostgreSQL object reference and a non-empty reason"
            );
            ensure!(
                allowances
                    .insert(
                        canonical_key(&entry.object),
                        (entry.object.clone(), entry.reason.clone())
                    )
                    .is_none(),
                "duplicate postgresCatalog.allow entry for {}",
                entry.object
            );
        }
        Ok(Self {
            allowances,
            ..Self::default()
        })
    }

    pub(super) fn conflicts(&mut self, conflicts: &[CatalogConflict], severity: CatalogConflicts) {
        for conflict in conflicts {
            let key = canonical_key(&conflict.object);
            let message =
                format!(
                "PostgreSQL catalog conflict {} ({}), {}:{}: migration value {}, catalog value {}",
                conflict.object, conflict.field, conflict.migration.file, conflict.migration.line,
                conflict.migration_value, conflict.catalog_value,
            );
            if let Some((_, reason)) = self.allowances.get(&key) {
                self.used.insert(key);
                self.warnings
                    .insert(format!("{message} (allowed: {reason})"));
            } else if severity == CatalogConflicts::Error {
                self.errors.insert(format!("Error: {message}"));
            } else {
                self.warnings.insert(message);
            }
        }
    }

    pub(super) fn skipped(&mut self, rule: &str) {
        self.warnings.insert(format!(
            "Skipped {rule}: PostgreSQL evidence is unavailable; supply --connection-env (connectionEnv in the Node API), or set schemaCatalogPath and include the relevant migrations"
        ));
    }

    pub(super) fn finish(mut self) -> (Vec<String>, Vec<String>) {
        for (key, (object, _)) in self.allowances {
            if !self.used.contains(&key) {
                self.warnings
                    .insert(format!("Stale postgresCatalog.allow entry for {object}"));
            }
        }
        (
            self.warnings.into_iter().collect(),
            self.errors.into_iter().collect(),
        )
    }
}

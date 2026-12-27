mod migration;
mod omissions;
pub use migration::migration_gaps;

use super::types::{ConflictAllowance, ConflictSeverity};
use crate::catalog::supplement::CatalogConflict;
use crate::{canonical_key, CatalogObjectRef};
use anyhow::{ensure, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Reports {
    allowances: BTreeMap<String, (String, String)>,
    used: BTreeSet<String>,
    compared: bool,
    // Mixed rule selections can encounter the same conflict in either order.
    // Annotate only after the ordinary warning/error sets have deduplicated it.
    shape_conflicts: BTreeSet<String>,
    pub warnings: BTreeSet<String>,
    pub errors: BTreeSet<String>,
}

impl Reports {
    pub fn missing_supplement(&mut self, path: &str) {
        self.warnings.insert(escape_controls(&format!(
            "PostgreSQL schemaCatalogPath {path} was not found. Using migration SQL only. Generate the catalog or remove schemaCatalogPath."
        )));
    }

    pub fn new(entries: &[ConflictAllowance]) -> Result<Self> {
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
                escape_controls(&entry.object)
            );
        }
        Ok(Self {
            allowances,
            ..Self::default()
        })
    }

    pub fn conflicts(&mut self, conflicts: &[CatalogConflict], severity: ConflictSeverity) {
        self.record_conflicts(conflicts, severity, false);
    }

    pub(super) fn record_conflicts(
        &mut self,
        conflicts: &[CatalogConflict],
        severity: ConflictSeverity,
        explain_shape: bool,
    ) {
        self.compared = true;
        for conflict in conflicts {
            let key = canonical_key(&conflict.object);
            let message = format!(
                "PostgreSQL catalog conflict {} ({}), {}:{}: migration value {}, catalog value {}",
                conflict.object,
                conflict.field,
                conflict.migration.file,
                conflict.migration.line,
                report_value(conflict.field, &conflict.migration_value),
                report_value(conflict.field, &conflict.catalog_value),
            );
            let (destination, message) = if let Some((_, reason)) = self.allowances.get(&key) {
                self.used.insert(key);
                (&mut self.warnings, format!("{message} (allowed: {reason})"))
            } else if severity == ConflictSeverity::Error {
                (&mut self.errors, format!("Error: {message}"))
            } else {
                (&mut self.warnings, message)
            };
            let message = escape_controls(&message);
            if explain_shape {
                self.shape_conflicts.insert(message.clone());
            }
            destination.insert(message);
        }
    }

    pub fn partial_indexes(&mut self) {
        self.warnings.insert("postgres-redundant-index checked the available indexes and skipped indexes without observed PostgreSQL state; regenerate the schema catalog or supply --connection-env".into());
    }

    pub fn skipped(&mut self, rule: &str) {
        self.warnings.insert(Self::skip_warning(rule));
    }

    pub fn skip_warning(rule: &str) -> String {
        format!(
            "Skipped {rule}: PostgreSQL evidence is unavailable; supply --connection-env (connectionEnv in the Node API), or set schemaCatalogPath and include the relevant migrations"
        )
    }

    pub fn skipped_database_side(&mut self, rule: &str) {
        self.warnings.insert(format!(
            "Skipped database-side {rule} for conflictTreatment: both: PostgreSQL database catalog evidence is unavailable; regenerate the schema catalog or supply --connection-env"
        ));
    }

    pub fn finish(mut self) -> (Vec<String>, Vec<String>) {
        for (key, (object, _)) in self.allowances {
            if self.compared && !self.used.contains(&key) {
                self.warnings.insert(format!(
                    "Stale postgresCatalog.allow entry for {}",
                    escape_controls(&object)
                ));
            }
        }
        let annotate = |mut message: String| {
            if self.shape_conflicts.contains(&message) {
                message.push_str(". Shape and naming findings use the migration value.");
            }
            message
        };
        (
            self.warnings.into_iter().map(annotate).collect(),
            self.errors.into_iter().map(annotate).collect(),
        )
    }
}

fn report_value(field: &str, value: &Value) -> String {
    if value.is_null()
        || matches!(
            field,
            "presence"
                | "nullable"
                | "generated"
                | "identity"
                | "ordinalPosition"
                | "relationKind"
                | "primaryKey"
                | "partitionOf"
                | "inheritedFrom"
                | "hasDescendants"
        )
    {
        value.to_string()
    } else {
        "[redacted]".to_string()
    }
}

pub fn escape_controls(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control()
            || matches!(
                character,
                '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
            )
        {
            output.extend(character.escape_default());
        } else {
            output.push(character);
        }
    }
    output
}

#[cfg(test)]
mod tests;

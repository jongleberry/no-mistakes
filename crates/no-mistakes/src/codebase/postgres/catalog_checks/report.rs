mod view;
pub(super) use view::{report_partial_for_evidence, schema_evidence};

use crate::config::v2::schema::{CatalogConflictAllowance, CatalogConflicts};
use crate::config::v2::Unanalyzable;
use anyhow::{ensure, Result};
use no_mistakes_postgres_engine::catalog::supplement::CatalogConflict;
use no_mistakes_postgres_engine::{canonical_key, CatalogObjectRef};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Reports {
    allowances: BTreeMap<String, (String, String)>,
    used: BTreeSet<String>,
    compared: bool,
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
                escape_controls(&entry.object)
            );
        }
        Ok(Self {
            allowances,
            ..Self::default()
        })
    }

    pub(super) fn conflicts(&mut self, conflicts: &[CatalogConflict], severity: CatalogConflicts) {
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
            if let Some((_, reason)) = self.allowances.get(&key) {
                self.used.insert(key);
                self.warnings
                    .insert(escape_controls(&format!("{message} (allowed: {reason})")));
            } else if severity == CatalogConflicts::Error {
                self.errors
                    .insert(escape_controls(&format!("Error: {message}")));
            } else {
                self.warnings.insert(escape_controls(&message));
            }
        }
    }

    pub(super) fn partial_indexes(&mut self) {
        self.warnings.insert("postgres-redundant-index checked the available indexes and skipped indexes without observed PostgreSQL state; regenerate the schema catalog or supply --connection-env".into());
    }

    pub(super) fn warn_without_catalog(
        &mut self,
        rule: &crate::config::v2::schema::RuleDef,
        warn: fn(&crate::config::v2::schema::RuleDef) -> Option<&'static str>,
    ) {
        self.warnings.extend(warn(rule).map(str::to_owned));
    }

    pub(super) fn skipped(&mut self, rule: &str) {
        self.warnings.insert(format!(
            "Skipped {rule}: PostgreSQL evidence is unavailable; supply --connection-env (connectionEnv in the Node API), or set schemaCatalogPath and include the relevant migrations"
        ));
    }

    pub(super) fn skipped_database_side(&mut self, rule: &str) {
        self.warnings.insert(format!(
            "Skipped database-side {rule} for conflictTreatment: both: PostgreSQL database catalog evidence is unavailable; regenerate the schema catalog or supply --connection-env"
        ));
    }

    pub(super) fn finish(mut self) -> (Vec<String>, Vec<String>) {
        for (key, (object, _)) in self.allowances {
            if self.compared && !self.used.contains(&key) {
                self.warnings.insert(format!(
                    "Stale postgresCatalog.allow entry for {}",
                    escape_controls(&object)
                ));
            }
        }
        (
            self.warnings.into_iter().collect(),
            self.errors.into_iter().collect(),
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

fn escape_controls(text: &str) -> String {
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

pub(super) fn warn_missing_function_inventory(
    rule: &crate::config::v2::schema::RuleDef,
    static_only: bool,
    reports: &mut Reports,
) {
    if static_only
        && rule.rule == "postgres-object-naming"
        && rule.options.get("patterns").is_some_and(|patterns| {
            patterns.get("function").is_some() || patterns.get("triggerFunction").is_some()
        })
    {
        reports.warnings.insert("postgres-object-naming cannot inspect function names from migration replay; supply --connection-env (connectionEnv in the Node API) or schemaCatalogPath".into());
    }
}

fn lock_evidence(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
    reports: &mut Reports,
) {
    if rule.rule == "postgres-lock-written-rows-only"
        && catalog.from_migrations()
        && !catalog.has_complete_row_security()
    {
        let spec = crate::codebase::rules::catalog_rule::catalog_rule_spec(&rule.rule);
        reports.warn_without_catalog(rule, spec.warning_without_catalog);
    }
}

pub(super) fn migration_gaps(
    reports: &mut Reports,
    statements: &[no_mistakes_postgres_engine::OpaqueSchemaStatement],
    policy: Unanalyzable,
) {
    let (messages, prefix) = match policy {
        Unanalyzable::Report => (&mut reports.errors, "Error: "),
        Unanalyzable::Advise => (&mut reports.warnings, ""),
        Unanalyzable::Ignore => return,
    };
    for statement in statements {
        messages.insert(format!(
            "{prefix}PostgreSQL schema evidence unavailable at {}:{}: {}",
            statement.file, statement.line, statement.reason
        ));
    }
}

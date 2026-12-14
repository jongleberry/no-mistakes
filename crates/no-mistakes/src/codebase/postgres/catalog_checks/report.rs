mod view;

use crate::config::v2::schema::{CatalogConflictAllowance, RuleDef};
use anyhow::Result;
pub(super) use no_mistakes_postgres_engine::catalog::checks::{
    escape_controls, migration_gaps, ConflictAllowance, Reports,
};
use no_mistakes_postgres_engine::CatalogObjectRef;
pub(super) use view::{report_partial_for_evidence, schema_evidence};

pub(super) fn new_reports(entries: &[CatalogConflictAllowance]) -> Result<Reports> {
    let converted: Vec<ConflictAllowance> = entries
        .iter()
        .map(|entry| ConflictAllowance {
            object: entry.object.clone(),
            reason: entry.reason.clone(),
        })
        .collect();
    Reports::new(&converted)
}

pub(super) fn warn_without_catalog(
    reports: &mut Reports,
    rule: &RuleDef,
    warn: fn(&RuleDef) -> Option<&'static str>,
) {
    reports.warnings.extend(warn(rule).map(str::to_owned));
}

fn lock_evidence(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &RuleDef,
    reports: &mut Reports,
) {
    if rule.rule == "postgres-lock-written-rows-only"
        && catalog.from_migrations()
        && !catalog.has_complete_row_security()
    {
        let spec = crate::codebase::rules::catalog_rule::catalog_rule_spec(&rule.rule);
        warn_without_catalog(reports, rule, spec.warning_without_catalog);
    }
}

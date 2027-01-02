use super::super::Evidence;
use super::{lock_evidence, Reports};
use no_mistakes_core::codebase::rules::catalog_rule::{
    catalog_rule_spec, CatalogCoverageRequirement,
};
use no_mistakes_core::config::v2::schema::RuleDef;

pub(in crate::postgres::catalog_checks) fn schema_evidence(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    evidence: Evidence,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
    reports: &mut Reports,
) {
    if rule.rule == "postgres-required-predicates"
        && catalog.is_migration_only()
        && rule
            .options
            .get("partitionKeys")
            .is_some_and(|value| value.as_str() == Some("require"))
        && (!evidence.partitions_complete
            || catalog.logical_tables().any(|table| {
                table.partition_key.as_ref().is_some_and(|key| {
                    key.strategy == no_mistakes_postgres_engine::PartitionStrategy::Range
                        && key.default_leaf_only.is_none()
                })
            }))
    {
        reports.warnings.insert("postgres-required-predicates checked known partition keys. Migration replay could not prove the full partition layout. Only a proven sole DEFAULT leaf exempts a range table. Supply a complete catalog to resolve the uncertainty.".into());
    }
    no_mistakes_postgres_engine::catalog_checks::view_evidence(reports, catalog, &rule.rule);
    lock_evidence(catalog, rule, reports);
}

pub(in crate::postgres::catalog_checks) fn report_partial_for_evidence(
    evidence: Evidence,
    rule: &RuleDef,
    reports: &mut Reports,
) {
    let spec = catalog_rule_spec(&rule.rule);
    match spec.coverage {
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys
            if rule.options.get("foreignKeys").is_none() && !evidence.columns_complete =>
        {
            reports.warnings.insert("postgres-column-naming checked available columns; some PostgreSQL column inventories are unavailable".into());
        }
        CatalogCoverageRequirement::UsableIndexes if !evidence.database_indexes_complete => {
            reports.partial_indexes();
        }
        _ => {}
    }
}

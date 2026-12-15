use super::super::Evidence;
use super::{escape_controls, lock_evidence, CatalogObjectRef, Reports};
use crate::codebase::rules::catalog_rule::{catalog_rule_spec, CatalogCoverageRequirement};
use crate::config::v2::schema::RuleDef;

fn view_evidence(
    reports: &mut Reports,
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
) {
    if rule.rule != "postgres-materialized-view-shape" || !catalog.from_migrations() {
        return;
    }
    for view in catalog.views().filter(|view| view.materialized) {
        let missing = match (view.definition.is_empty(), view.indexes.is_none()) {
            (true, true) => "definition and index inventory",
            (true, false) => "definition",
            (false, true) => "index inventory",
            (false, false) => continue,
        };
        let object = CatalogObjectRef::MaterializedView(view.name.clone());
        let location = catalog
            .migration_location(&object)
            .map(|site| format!(" at {}:{}", site.file, site.line))
            .unwrap_or_default();
        let detail = catalog
            .migration_view_definition_gap(&view.name)
            .filter(|_| view.definition.is_empty())
            .map(|gap| format!(" ({gap})"))
            .unwrap_or_default();
        reports.warnings.insert(escape_controls(&format!(
            "postgres-materialized-view-shape: {object}{location} has no proven {missing}{detail}; supply a complete schema catalog or a live database to check it"
        )));
    }
}

pub(in crate::codebase::postgres::catalog_checks) fn schema_evidence(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    evidence: Evidence,
    rule: &crate::config::v2::schema::RuleDef,
    reports: &mut Reports,
) {
    if rule.rule == "postgres-required-predicates"
        && catalog.is_migration_only()
        && rule
            .options
            .get("partitionKeys")
            .is_some_and(|value| value == "require")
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
    view_evidence(reports, catalog, rule);
    lock_evidence(catalog, rule, reports);
}

pub(in crate::codebase::postgres::catalog_checks) fn report_partial_for_evidence(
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

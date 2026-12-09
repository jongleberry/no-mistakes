use super::{escape_controls, lock_evidence, CatalogObjectRef, Reports};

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
        reports.warnings.insert(escape_controls(&format!(
            "postgres-materialized-view-shape: {object}{location} has no proven {missing}; supply a complete schema catalog or a live database to check it"
        )));
    }
}

pub(in crate::codebase::postgres::catalog_checks) fn schema_evidence(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
    reports: &mut Reports,
) {
    view_evidence(reports, catalog, rule);
    lock_evidence(catalog, rule, reports);
}

use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;

pub(in super::super) fn report_deferred_type(
    facts: &CheckFactMap,
    rule: &str,
    catalog: &crate::postgres::SchemaCatalog,
    deferred: no_mistakes_postgres_engine::Deferred,
) {
    if let Some(origin) = deferred
        .0
        .filter(|_| catalog.migration_anchor().is_some() && facts.has_catalog_projections())
    {
        facts.postgres_map().deferred_warnings.lock().expect("projection warnings").insert(format!(
            "{rule} skipped checks with unresolved PostgreSQL column types (first at {}:{}); include their declarations in sqlInclude or supply --connection-env or schemaCatalogPath",
            origin.file, origin.line
        ));
    }
}

pub(crate) fn deferred_postgres_warnings(facts: &CheckFactMap) -> Vec<String> {
    facts
        .postgres_map()
        .deferred_warnings
        .lock()
        .expect("projection warnings")
        .iter()
        .cloned()
        .collect()
}

pub(in super::super) fn validate_saved_catalog_version(
    facts: &CheckFactMap,
    path: &str,
) -> anyhow::Result<()> {
    let normalized = no_mistakes_invocation::RepoPath::slash_os_display(
        &crate::postgres::normalize_schema_catalog_path(path)?,
    );
    if let Some(Err(error)) = facts.postgres_map().catalogs.get(&normalized) {
        if error.is::<no_mistakes_postgres_engine::catalog::UnsupportedSavedCatalog>() {
            return Err(anyhow::anyhow!(error.to_string()));
        }
    }
    Ok(())
}

pub(in super::super) fn postgres_schema_catalog<'a>(
    facts: &'a CheckFactMap,
    path: &str,
) -> anyhow::Result<&'a crate::postgres::SchemaCatalog> {
    let catalog = postgres_ordering_catalog(facts, path)?;
    if catalog.coverage() != crate::postgres::CatalogCoverage::Complete
        && !facts.postgres_map().partial_catalogs.contains(path)
    {
        anyhow::bail!("schemaCatalogPath {path} has ordering-only coverage; this rule requires a complete schema catalog");
    }
    Ok(catalog)
}

pub(in super::super) fn postgres_ordering_catalog<'a>(
    facts: &'a CheckFactMap,
    path: &str,
) -> anyhow::Result<&'a crate::postgres::SchemaCatalog> {
    let normalized = no_mistakes_invocation::RepoPath::slash_os_display(
        &crate::postgres::normalize_schema_catalog_path(path)?,
    );
    match facts.postgres_map().catalogs.get(&normalized) {
        Some(Ok(catalog)) => Ok(catalog),
        Some(Err(error)) => Err(anyhow::anyhow!(error.to_string())),
        None => Err(anyhow::anyhow!(
            "prepared schema catalog is missing for schemaCatalogPath {path}"
        )),
    }
}

pub(in super::super) fn has_catalog_projections(facts: &CheckFactMap) -> bool {
    !facts.postgres_map().catalog_projection_paths.is_empty()
}

pub(in super::super) fn catalog_projection_path<'a>(
    facts: &'a CheckFactMap,
    alias: &str,
) -> Option<Option<&'a str>> {
    facts
        .postgres_map()
        .catalog_projection_paths
        .get(alias)
        .map(Option::as_deref)
}

pub(in super::super) fn catalog_report_path<'a>(
    facts: &'a CheckFactMap,
    alias: &'a str,
) -> &'a str {
    catalog_projection_path(facts, alias)
        .map_or(alias, |origin| origin.unwrap_or("<postgres-schema>"))
}

pub(in super::super) fn catalog_matches_path(
    facts: &CheckFactMap,
    alias: &str,
    matches: impl FnOnce(&std::path::Path) -> bool,
) -> bool {
    catalog_projection_path(facts, alias)
        .unwrap_or(Some(alias))
        .is_none_or(|path| matches(std::path::Path::new(path)))
}

pub(in super::super) fn with_catalog_projections(
    facts: &CheckFactMap,
    partial_catalogs: &std::collections::BTreeSet<String>,
    projection_paths: &std::collections::BTreeMap<String, Option<String>>,
    catalogs: std::collections::BTreeMap<String, std::sync::Arc<crate::postgres::SchemaCatalog>>,
) -> CheckFactMap {
    let mut next =
        facts.view_with_supplemental(&CheckFactMap::default(), facts.graph_files.clone());
    let mut postgres = facts.postgres_map().clone();
    postgres.deferred_warnings = Default::default();
    postgres
        .catalog_projection_paths
        .extend(projection_paths.clone());
    postgres
        .partial_catalogs
        .extend(partial_catalogs.iter().cloned());
    postgres.catalogs.extend(
        catalogs
            .into_iter()
            .map(|(key, catalog)| (key, Ok(catalog))),
    );
    next.postgres_payload = postgres.into_payload();
    next
}

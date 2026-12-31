use crate::codebase::check_facts::CheckFactMap;

impl CheckFactMap {
    #[doc(hidden)]
    pub fn report_deferred_type(
        &self,
        rule: &str,
        catalog: &crate::codebase::postgres::SchemaCatalog,
        deferred: no_mistakes_postgres_engine::Deferred,
    ) {
        if let Some(origin) = deferred
            .0
            .filter(|_| catalog.migration_anchor().is_some() && self.has_catalog_projections())
        {
            self.postgres_map().deferred_warnings.lock().expect("projection warnings").insert(format!(
                "{rule} skipped checks with unresolved PostgreSQL column types (first at {}:{}); include their declarations in sqlInclude or supply --connection-env or schemaCatalogPath",
                origin.file,origin.line));
        }
    }

    pub fn deferred_postgres_warnings(&self) -> Vec<String> {
        self.postgres_map()
            .deferred_warnings
            .lock()
            .expect("projection warnings")
            .iter()
            .cloned()
            .collect()
    }

    pub(crate) fn validate_saved_catalog_version(&self, path: &str) -> anyhow::Result<()> {
        let normalized = no_mistakes_invocation::RepoPath::slash_os_display(
            &crate::codebase::postgres::normalize_schema_catalog_path(path)?,
        );
        if let Some(Err(error)) = self.postgres_map().catalogs.get(&normalized) {
            if error.is::<no_mistakes_postgres_engine::catalog::UnsupportedSavedCatalog>() {
                return Err(anyhow::anyhow!(error.to_string()));
            }
        }
        Ok(())
    }

    #[doc(hidden)]
    pub fn postgres_schema_catalog(
        &self,
        path: &str,
    ) -> anyhow::Result<&crate::codebase::postgres::SchemaCatalog> {
        let catalog = self.postgres_ordering_catalog(path)?;
        if catalog.coverage() != crate::codebase::postgres::CatalogCoverage::Complete
            && !self.postgres_map().partial_catalogs.contains(path)
        {
            anyhow::bail!("schemaCatalogPath {path} has ordering-only coverage; this rule requires a complete schema catalog");
        }
        Ok(catalog)
    }

    pub fn postgres_ordering_catalog(
        &self,
        path: &str,
    ) -> anyhow::Result<&crate::codebase::postgres::SchemaCatalog> {
        let normalized = no_mistakes_invocation::RepoPath::slash_os_display(
            &crate::codebase::postgres::normalize_schema_catalog_path(path)?,
        );
        match self.postgres_map().catalogs.get(&normalized) {
            Some(Ok(catalog)) => Ok(catalog),
            Some(Err(error)) => Err(anyhow::anyhow!(error.to_string())),
            None => Err(anyhow::anyhow!(
                "prepared schema catalog is missing for schemaCatalogPath {path}"
            )),
        }
    }
}

impl CheckFactMap {
    pub(crate) fn has_catalog_projections(&self) -> bool {
        !self.postgres_map().catalog_projection_paths.is_empty()
            || !self.postgres_map().django.is_empty()
    }

    #[doc(hidden)]
    pub fn catalog_projection_path(&self, alias: &str) -> Option<Option<&str>> {
        self.postgres_map()
            .catalog_projection_paths
            .get(alias)
            .map(Option::as_deref)
    }

    #[doc(hidden)]
    pub fn catalog_report_path<'a>(&'a self, alias: &'a str) -> &'a str {
        self.catalog_projection_path(alias)
            .map_or(alias, |origin| origin.unwrap_or("<postgres-schema>"))
    }

    #[doc(hidden)]
    pub fn catalog_matches_path(
        &self,
        alias: &str,
        matches: impl FnOnce(&std::path::Path) -> bool,
    ) -> bool {
        self.catalog_projection_path(alias)
            .unwrap_or(Some(alias))
            .is_none_or(|path| matches(std::path::Path::new(path)))
    }

    #[doc(hidden)]
    pub fn with_catalog_projections(
        &self,
        partial_catalogs: &std::collections::BTreeSet<String>,
        projection_paths: &std::collections::BTreeMap<String, Option<String>>,
        catalogs: std::collections::BTreeMap<
            String,
            std::sync::Arc<crate::codebase::postgres::SchemaCatalog>,
        >,
    ) -> Self {
        let mut facts = self.view_with_supplemental(&Self::default(), self.graph_files.clone());
        let mut postgres = self.postgres_map().clone();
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
        facts.postgres_payload = postgres.into_payload();
        facts
    }
}

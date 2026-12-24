impl PlaywrightModuleResolution {
    pub(crate) fn resolved_path(&self, imported: &str, importing_file: &Path) -> Option<std::path::PathBuf> {
        match self.identity(imported, importing_file) {
            Some(ModuleIdentity::Path(path)) => Some(path),
            _ => None,
        }
    }

    pub(crate) fn strict_modules_match(&self, root: &Path, configured: &str, imported: &str, importing_file: &Path) -> bool {
        let configured_path =
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(configured)));
        if self.visible_files.contains(&configured_path) {
            return self.resolved_path(imported, importing_file).as_ref() == Some(&configured_path);
        }
        match (self.identity(configured, importing_file), self.identity(imported, importing_file)) {
            (Some(configured), Some(imported)) => configured == imported,
            _ => false,
        }
    }

    pub(crate) fn catalog(&self, root: &Path) -> Arc<crate::codebase::ts_resolver::TsConfigCatalog> {
        match &self.tsconfig {
            PlaywrightTsConfig::Single(config) => Arc::new(crate::codebase::ts_resolver::TsConfigCatalog::forced(root, config.as_ref().clone(), None)),
            PlaywrightTsConfig::Catalog => Arc::clone(&self.catalog_resolver.as_ref().expect("catalog facade").catalog),
        }
    }
}
impl PlaywrightModuleResolution {
    /// The tsconfig catalog, when discovered per importer, and the workspace.
    pub(crate) fn prepared_imports(&self) -> crate::codebase::import_lookup::PreparedImportParts {
        let catalog = self.catalog_resolver.as_ref();
        (catalog.map(|resolver| Arc::clone(&resolver.catalog)), Arc::clone(&self.workspace))
    }
}
impl super::PlaywrightFactPlan {
    pub(crate) fn shared_module_resolution(&self) -> Option<Arc<PlaywrightModuleResolution>> {
        self.module_resolution.clone()
    }
}

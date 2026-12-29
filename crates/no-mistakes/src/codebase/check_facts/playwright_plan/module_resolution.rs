use super::PlaywrightFactPlan;
use crate::fx::PathSet;
use std::path::Path;
use std::sync::Arc;

#[path = "module_resolution_catalog.rs"]
mod catalog;
use catalog::CatalogModuleResolver;
#[path = "module_resolution_path.rs"]
mod path_match;
use path_match::{identities_match, identity_from_resolver, ModuleIdentity};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "module_resolution_test_support.rs"]
mod tests;

pub(crate) struct PlaywrightModuleResolution {
    tsconfig: PlaywrightTsConfig,
    workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    visible_files: Arc<PathSet>,
    remapper: Arc<crate::codebase::ts_source::FrozenPathRemapper>,
    cache: Arc<crate::codebase::ts_resolver::ImportResolutionCache>,
    catalog_resolver: Option<CatalogModuleResolver>,
}

enum PlaywrightTsConfig {
    Single(Arc<crate::codebase::ts_resolver::TsConfig>),
    Catalog,
}

include!("module_resolution_routes.rs");

impl no_mistakes_playwright::selectors::ModuleMatcher for PlaywrightModuleResolution {
    fn modules_match(&self, configured: &str, imported: &str, importing_file: &Path) -> bool {
        Self::modules_match(self, configured, imported, importing_file)
    }
}

impl PlaywrightModuleResolution {
    pub(crate) fn new(
        tsconfig: Arc<crate::codebase::ts_resolver::TsConfig>,
        workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
        visible_files: Arc<PathSet>,
    ) -> Self {
        let remapper = Arc::new(crate::codebase::ts_source::FrozenPathRemapper::from_paths(
            visible_files.iter().cloned(),
        ));
        Self {
            tsconfig: PlaywrightTsConfig::Single(tsconfig),
            workspace,
            visible_files: Arc::clone(&visible_files),
            remapper,
            cache: Arc::new(crate::codebase::ts_resolver::ImportResolutionCache::default()),
            catalog_resolver: None,
        }
    }

    pub(crate) fn with_catalog(
        tsconfig_catalog: Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
        workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
        visible_files: Arc<PathSet>,
    ) -> Self {
        let remapper = Arc::new(crate::codebase::ts_source::FrozenPathRemapper::from_paths(
            visible_files.iter().cloned(),
        ));
        let catalog_resolver = CatalogModuleResolver::new(tsconfig_catalog, Arc::clone(&remapper));
        Self {
            tsconfig: PlaywrightTsConfig::Catalog,
            workspace,
            visible_files: Arc::clone(&visible_files),
            remapper,
            cache: Arc::new(crate::codebase::ts_resolver::ImportResolutionCache::default()),
            catalog_resolver: Some(catalog_resolver),
        }
    }

    pub(crate) fn modules_match(
        &self,
        configured: &str,
        imported: &str,
        importing_file: &Path,
    ) -> bool {
        identities_match(
            configured,
            self.identity(configured, importing_file),
            self.identity(imported, importing_file),
        )
    }

    pub(crate) fn support_path(
        &self,
        specifier: &str,
        importer: &Path,
    ) -> Option<std::path::PathBuf> {
        match self.identity(specifier, importer)? {
            ModuleIdentity::Path(path) => Some(path),
            ModuleIdentity::External(_) => None,
        }
    }

    pub(crate) fn graph_classifications(
        &self,
        catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        graph_files: &crate::codebase::dependencies::graph::GraphFiles,
    ) -> Option<&crate::codebase::ts_resolver::ImportResolutionCache> {
        let resolver = self.catalog_resolver.as_ref()?;
        // Workspace and TS resolution must see the same paths in both projections.
        let visible = self.remapper.shared_normalized_visible();
        (std::ptr::eq(catalog, resolver.catalog.as_ref())
            && std::ptr::eq(workspace, self.workspace.as_ref())
            && visible.len() == graph_files.visible_len()
            && graph_files
                .iter_visible()
                .all(|path| visible.contains(path)))
        .then_some(&resolver.classifications)
    }

    fn identity(&self, specifier: &str, importing_file: &Path) -> Option<ModuleIdentity> {
        match &self.tsconfig {
            PlaywrightTsConfig::Single(tsconfig) => {
                let resolver = crate::codebase::ts_resolver::ImportResolver::new(tsconfig)
                    .with_visible(&self.visible_files)
                    .with_shared_cache(&self.cache);
                identity_from_resolver(
                    &resolver,
                    specifier,
                    importing_file,
                    &self.workspace,
                    &self.visible_files,
                    &self.remapper,
                )
            }
            PlaywrightTsConfig::Catalog => {
                let resolver = self.catalog_resolver.as_ref().expect("catalog facade");
                let classification = resolver.classify(specifier, importing_file, &self.workspace);
                if let Some(path) = classification
                    .import_classification
                    .runtime_preferred_path()
                {
                    return self.remapper.remap(path).map(ModuleIdentity::Path);
                }
                (classification
                    .import_classification
                    .is_unresolved_external()
                    && classification.is_external_terminal)
                    .then(|| ModuleIdentity::External(specifier.to_string()))
            }
        }
    }
}

impl PlaywrightFactPlan {
    pub(crate) fn configure_module_resolution(
        &mut self,
        tsconfig: Arc<crate::codebase::ts_resolver::TsConfig>,
        workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
        visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
        root: &Path,
    ) {
        let visible_files = Arc::new(
            visible_paths
                .paths_for(root)
                .iter()
                .map(|path| crate::codebase::ts_resolver::normalize_path(path))
                .collect(),
        );
        self.set_module_resolution(Arc::new(PlaywrightModuleResolution::new(
            tsconfig,
            workspace,
            visible_files,
        )));
    }

    pub fn configure_module_resolution_with_catalog(
        &mut self,
        tsconfig_catalog: Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
        workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
        visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
        root: &Path,
    ) {
        let visible_files = Arc::new(
            visible_paths
                .paths_for(root)
                .iter()
                .map(|path| crate::codebase::ts_resolver::normalize_path(path))
                .collect(),
        );
        self.set_module_resolution(Arc::new(PlaywrightModuleResolution::with_catalog(
            tsconfig_catalog,
            workspace,
            visible_files,
        )));
    }

    pub(crate) fn set_module_resolution(&mut self, resolution: Arc<PlaywrightModuleResolution>) {
        self.module_resolution = Some(resolution);
    }

    pub(crate) fn module_resolution(&self) -> Option<&PlaywrightModuleResolution> {
        self.module_resolution.as_deref()
    }
}

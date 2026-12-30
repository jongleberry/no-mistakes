use super::{
    package_analysis::load_indexed_from_source_store, workspace_resolution::IndexedWorkspaceMap,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use manifest_cache::ManifestCache;

mod identity;
mod manifest_cache;
mod policy;
mod tsconfig;
use identity::manifest_key;
pub(crate) use tsconfig::ConfigWithEmit;

type LoadedConfig = (Arc<crate::config::v2::NoMistakesConfig>, Option<PathBuf>);

/// Immutable request-scoped ownership boundary for discovered files and source text.
///
#[doc(hidden)]
pub struct AnalysisDataset {
    root: PathBuf,
    observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    visible_paths: Arc<super::ts_source::VisiblePathSnapshot>,
    root_sources: Arc<super::ts_source::SourceStore>,
    workspace: std::sync::OnceLock<Arc<IndexedWorkspaceMap>>,
    config_path: Arc<ManifestCache<crate::config::v2::discover::ConfigSelection>>,
    config: Arc<ManifestCache<crate::config::v2::NoMistakesConfig>>,
    tsconfig: ManifestCache<ConfigWithEmit>,
}

impl AnalysisDataset {
    #[doc(hidden)]
    pub fn new_observed(
        root: &Path,
        observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    ) -> Self {
        Self::from_snapshot_observed(
            root,
            Arc::new(super::ts_source::VisiblePathSnapshot::new_observed(
                root,
                observer.clone(),
            )),
            observer,
        )
    }

    pub(crate) fn from_snapshot_observed(
        root: &Path,
        visible_paths: Arc<super::ts_source::VisiblePathSnapshot>,
        observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    ) -> Self {
        let root = super::ts_resolver::normalize_path(root);
        let root_sources = visible_paths.source_store_for(&root);
        Self {
            root,
            observer,
            visible_paths,
            root_sources,
            workspace: std::sync::OnceLock::new(),
            config_path: Arc::default(),
            config: Arc::default(),
            tsconfig: ManifestCache::default(),
        }
    }

    pub(crate) fn paths_for(&self, root: &Path) -> Arc<Vec<PathBuf>> {
        self.visible_paths.paths_for(root)
    }

    #[doc(hidden)]
    pub fn sources_for(&self, root: &Path) -> Arc<super::ts_source::SourceStore> {
        if super::ts_resolver::normalize_path(root) == self.root {
            return Arc::clone(&self.root_sources);
        }
        self.visible_paths.source_store_for(root)
    }
    #[doc(hidden)]
    pub fn config(
        &self,
        config_path: Option<&Path>,
    ) -> anyhow::Result<Arc<crate::config::v2::NoMistakesConfig>> {
        self.config_with_path(config_path).map(|(config, _)| config)
    }

    pub(crate) fn config_with_path(
        &self,
        config_path: Option<&Path>,
    ) -> anyhow::Result<LoadedConfig> {
        let loaded = self.load_config(config_path, true)?;
        self.root_sources
            .configure_reads(&self.root, &loaded.0.filesystem)?;
        Ok(loaded)
    }

    #[doc(hidden)]
    pub fn source_config(
        &self,
        path: Option<&Path>,
    ) -> anyhow::Result<Arc<crate::config::v2::NoMistakesConfig>> {
        self.load_config(path, false).map(|loaded| loaded.0)
    }

    fn load_config(
        &self,
        config_path: Option<&Path>,
        observe: bool,
    ) -> anyhow::Result<LoadedConfig> {
        let record = |metric| {
            if observe {
                self.increment(metric, 1);
            }
        };
        record("manifest.requests");
        let visible_paths = self.paths_for(&self.root);
        let selector_key = manifest_key(&self.root, config_path);
        let selected = self.config_path.load(selector_key, || {
            crate::config::v2::select_config_from_visible(&self.root, config_path, &visible_paths)
                .map(Arc::new)
                .map_err(|error| Arc::<str>::from(format!("{error:#}")))
        });
        if selected.value.is_err() {
            if selected.loaded {
                record("manifest.errors");
            } else {
                record("manifest.cache_hits");
            }
        }
        let effective_path = selected
            .value
            .map_err(|error| anyhow::anyhow!(error.to_string()))?;
        let key = if effective_path.fragments.is_empty() {
            effective_path
                .primary
                .as_deref()
                .map(super::ts_resolver::normalize_path)
        } else {
            manifest_key(&self.root, config_path)
        };
        let loaded = self.config.load(key, || {
            crate::config::v2::load_v2_config_from_selected_source_store(
                &self.root,
                &effective_path,
                &self.root_sources,
            )
            .map(Arc::new)
            .map_err(|error| Arc::<str>::from(format!("{error:#}")))
        });
        if loaded.loaded {
            record("manifest.parses");
            if loaded.value.is_err() {
                record("manifest.errors");
            }
        } else {
            record("manifest.cache_hits");
        }
        let config = loaded
            .value
            .map_err(|error| anyhow::anyhow!(error.to_string()))?;
        Ok((
            config,
            effective_path.primary.clone().or_else(|| {
                effective_path
                    .fragments
                    .first()
                    .map(|(path, _)| path.clone())
            }),
        ))
    }

    pub(crate) fn workspace(&self) -> Arc<IndexedWorkspaceMap> {
        self.workspace
            .get_or_init(|| {
                self.increment("workspace.builds", 1);
                let loaded = load_indexed_from_source_store(&self.root, &self.root_sources);
                Arc::new(loaded.unwrap_or_default())
            })
            .clone()
    }

    pub(crate) fn visible_paths(&self) -> &super::ts_source::VisiblePathSnapshot {
        self.visible_paths.as_ref()
    }

    pub(crate) fn visible_paths_arc(&self) -> Arc<super::ts_source::VisiblePathSnapshot> {
        Arc::clone(&self.visible_paths)
    }

    fn increment(&self, metric: &'static str, amount: u64) {
        if let Some(observer) = &self.observer {
            observer.increment(metric, amount);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

use super::AnalysisDataset;
use crate::codebase::ts_resolver::{self, TsConfig};
use anyhow::Context;
use std::path::Path;
use std::sync::Arc;

pub(crate) type ConfigWithEmit = (
    Arc<TsConfig>,
    crate::codebase::ts_resolver::EmitOptions,
    Arc<[String]>,
);

impl AnalysisDataset {
    /// Single-file and batch queries use the same visible configuration for
    /// aliases, emit, and custom conditions. Automatic discovery is best effort in both cases.
    pub(crate) fn nearest_config(
        &self,
        file: &Path,
        visible: &crate::fx::PathSet,
    ) -> ConfigWithEmit {
        let nearest = ts_resolver::find_tsconfig_from_normalized_visible(file, visible);
        if let Some(ref path) = nearest {
            if let Ok(selected) = self.tsconfig_with_emit(Some(path)) {
                return (*selected).clone();
            }
        }
        let dir = if nearest.is_some() { &self.root } else { file };
        (
            Arc::new(TsConfig {
                dir: dir.to_owned(),
                paths_dir: dir.to_owned(),
                ..Default::default()
            }),
            Default::default(),
            Arc::from([]),
        )
    }

    /// Match the resolver's ownership decision. Keep automatic discovery's
    /// fallback for loose files with no catalog entry.
    pub(crate) fn importer_config(
        &self,
        file: &Path,
        visible: &crate::fx::PathSet,
        catalog: &ts_resolver::TsConfigCatalog,
    ) -> ConfigWithEmit {
        catalog
            .provenance_for(file)
            .config
            .and_then(|path| self.tsconfig_with_emit(Some(&path)).ok())
            .map(|selected| (*selected).clone())
            .unwrap_or_else(|| self.nearest_config(file, visible))
    }

    pub(crate) fn tsconfig(
        &self,
        tsconfig_path: Option<&Path>,
    ) -> anyhow::Result<Arc<ts_resolver::TsConfig>> {
        Ok(self.tsconfig_with_emit(tsconfig_path)?.0.clone())
    }

    pub(crate) fn tsconfig_with_emit(
        &self,
        tsconfig_path: Option<&Path>,
    ) -> anyhow::Result<Arc<ConfigWithEmit>> {
        self.increment("manifest.requests", 1);

        let key = tsconfig_path
            .and_then(|path| super::manifest_key(&self.root, Some(path)))
            .or_else(|| {
                ts_resolver::find_tsconfig_from_visible(&self.root, &self.paths_for(&self.root))
            });
        let loaded = self.tsconfig.load(key.clone(), || {
            let selected = match key {
                Some(path) => {
                    ts_resolver::load_tsconfig_with_options(&path, Some(&self.root_sources))
                        .with_context(|| format!("loading tsconfig {}", path.display()))
                }
                None => Ok(ts_resolver::LoadedTsConfig {
                    config: TsConfig {
                        dir: self.root.clone(),
                        paths_dir: self.root.clone(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            };
            selected
                .map(|loaded| {
                    Arc::new((
                        Arc::new(loaded.config),
                        loaded.emit,
                        Arc::from(loaded.custom_conditions),
                    ))
                })
                .map_err(|error| Arc::<str>::from(format!("{error:#}")))
        });
        if loaded.loaded {
            self.increment("manifest.parses", 1);
            if loaded.value.is_err() {
                self.increment("manifest.errors", 1);
            }
        } else {
            self.increment("manifest.cache_hits", 1);
        }
        loaded
            .value
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}

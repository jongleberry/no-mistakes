use crate::codebase::analysis_dataset::ConfigWithEmit;
use crate::codebase::dependencies::extract::is_tsx_file;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::{normalize_path, PreparedVisible, TsConfig};
use crate::codebase::ts_source::discover_files_from_visible;
use crate::codebase::ts_symbols::{extract_symbols_at_path, FileSymbols};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

mod skipped;
mod targets;
pub(crate) use targets::{
    resolve_input_file_checked, resolve_input_files_checked, resolve_target_with_config,
    resolve_targets, resolve_targets_with_config, resolve_targets_with_session,
};

/// Shared root, config and normalized target for lightweight queries.
pub(crate) struct Target {
    pub root: PathBuf,
    pub visible_paths: Arc<crate::codebase::ts_source::VisiblePathSnapshot>,
    pub abs_file: PathBuf,
    pub session: Arc<crate::codebase::analysis_session::AnalysisSession>,
    pub sources: Arc<crate::codebase::ts_source::SourceStore>,
    dataset: Arc<crate::codebase::analysis_dataset::AnalysisDataset>,
    explicit_tsconfig: Option<PathBuf>,
    pub(crate) explicit_config: Option<PathBuf>,
    visible_files: Arc<OnceLock<PreparedVisible>>,
    tsconfig: OnceLock<std::result::Result<ConfigWithEmit, String>>,
}

/// Repository-wide inputs that only reverse queries require. Keeping these out
/// of [`Target`] lets single-file queries stay single-file queries.
pub(crate) struct ReversePrepared {
    pub graph_files: crate::codebase::dependencies::graph::GraphFiles,
    pub tsconfig_catalog: Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    pub workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    pub runtime_workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
}

pub(crate) fn resolve_target(
    file: &Path,
    root: Option<&Path>,
    tsconfig: Option<&Path>,
) -> Result<Target> {
    let files = vec![file.to_path_buf()];
    Ok(resolve_targets(&files, root, tsconfig)?.remove(0))
}

impl Target {
    pub(crate) fn validate_explicit_tsconfig(&self) -> Result<()> {
        if self.explicit_tsconfig.is_some() {
            self.tsconfig()?;
        }
        Ok(())
    }

    pub(crate) fn visible_files(&self) -> &crate::fx::PathSet {
        self.visible_scope().paths_arc()
    }

    pub(super) fn visible_scope(&self) -> &PreparedVisible {
        self.visible_files.get_or_init(|| {
            self.dataset
                .paths_for(&self.root)
                .iter()
                .map(|path| normalize_path(path))
                .collect()
        })
    }

    pub(crate) fn workspace(
        &self,
    ) -> Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap> {
        self.dataset.workspace()
    }

    pub(crate) fn config(
        &self,
        path: Option<&Path>,
    ) -> Result<Arc<crate::config::v2::NoMistakesConfig>> {
        self.dataset.config(path)
    }

    /// Resolve the one configuration a single-file query needs. Reverse
    /// indexes use the covering config of each importer, while target-facing
    /// re-export rendering uses this nearest visible config for parity with
    /// `exports-of --no-importers`.
    pub(crate) fn tsconfig(&self) -> Result<&TsConfig> {
        Ok(&self.config_with_emit()?.0)
    }

    pub(super) fn config_with_emit(&self) -> Result<&ConfigWithEmit> {
        self.tsconfig
            .get_or_init(|| match self.explicit_tsconfig.as_deref() {
                Some(path) => self
                    .dataset
                    .tsconfig_with_emit(Some(path))
                    .map(|selected| (*selected).clone())
                    .map_err(|error| format!("{error:#}")),
                None => Ok(self
                    .dataset
                    .nearest_config(&self.abs_file, self.visible_files())),
            })
            .as_ref()
            .map_err(|error| anyhow::anyhow!(error.clone()))
    }

    pub(crate) fn prepare_reverse(&self) -> Result<ReversePrepared> {
        let mut prepared = self.prepare_reverse_base(false)?;
        prepared.graph_files.add_explicit_root(&self.abs_file);
        Ok(prepared)
    }

    pub(crate) fn prepare_call_sites_base(&self) -> Result<ReversePrepared> {
        self.prepare_reverse_base(true)
    }

    fn prepare_reverse_base(&self, caller_configs: bool) -> Result<ReversePrepared> {
        let visible_paths = self.dataset.paths_for(&self.root);
        let all = discover_files_from_visible(&self.root, &[], &visible_paths);
        let mut graph_files = GraphFiles::from_files_with_resource_candidates(
            all,
            self.visible_paths.paths_for(&self.root).as_ref().clone(),
        );
        graph_files.query_imports = self.query_links()?;
        graph_files.set_deferred_skipped_candidates(
            &self.root,
            Arc::clone(&visible_paths),
            Vec::new(),
            true,
        );
        let runtime_workspace = self.dataset.workspace();
        let workspace = runtime_workspace.for_reverse_queries();
        let tsconfig_catalog = match &self.explicit_tsconfig {
            Some(path) => crate::codebase::ts_resolver::TsConfigCatalog::forced(
                &self.root,
                self.tsconfig()?.clone(),
                Some(path.clone()),
            ),
            // Calls need each importer's own paths even without a baseUrl.
            None if caller_configs => crate::codebase::ts_resolver::CatalogBuilder::new(
                &self.root,
                &[],
                &visible_paths,
                Some(&self.sources),
                Some(&workspace),
            )
            .with_visible_covering_ownership()
            .build(),
            None => crate::codebase::ts_resolver::TsConfigCatalog::covering_with_workspace(
                &self.root,
                &visible_paths,
                &self.sources,
                &workspace,
            ),
        };
        Ok(ReversePrepared {
            graph_files,
            tsconfig_catalog: Arc::new(tsconfig_catalog),
            workspace,
            runtime_workspace,
        })
    }
}

/// Resolve the target file against `--root` first, falling back to cwd, then
/// normalize it lexically so it matches discovered/resolved paths.
fn resolve_input_file(file: &Path, root: &Path, cwd: &Path) -> PathBuf {
    let from_root = crate::config::resolve(root, file);
    let abs = if file.is_absolute() || from_root.exists() {
        from_root
    } else {
        crate::config::resolve(cwd, file)
    };
    normalize_path(&abs)
}

/// Render a path relative to `root` as a forward-slashed string for output, so
/// query JSON/paths match the rest of the CLI on every platform (including
/// Windows, where `Path::display` would otherwise use `\`).
pub(crate) fn rel_str(abs: &Path, root: &Path) -> String {
    crate::codebase::ts_source::relative_slash_path(root, abs)
}

/// Parse top-level exports and named imports with file-scoped errors.
pub(crate) fn read_symbols(
    abs_file: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<FileSymbols> {
    let source = sources
        .read_source_path(abs_file)
        .context(format!("reading {}", abs_file.display()))?;
    extract_symbols_at_path(abs_file, &source, is_tsx_file(abs_file))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

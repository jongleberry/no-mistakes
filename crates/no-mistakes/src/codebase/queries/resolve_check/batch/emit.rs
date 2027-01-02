use crate::codebase::analysis_dataset::ConfigWithEmit;
use crate::codebase::analysis_session::AnalysisSession;
use std::path::{Path, PathBuf};

pub(super) struct ImportConfig {
    pub(super) tsconfig_path: Option<PathBuf>,
    pub(super) resolution: ConfigWithEmit,
    pub(super) roles: crate::codebase::ts_resolver::EmitOptions,
}

/// Resolve aliases, modes and conditions even for excluded files.
/// Only role labels use the owning project's emit options.
/// An explicit configuration is authoritative, even when ignored by Git.
pub(super) fn import_configs<'a>(
    root: &Path,
    session: &AnalysisSession,
    explicit: Option<&Path>,
    files: impl Iterator<Item = &'a Path> + Clone,
    visible: &crate::fx::PathSet,
) -> anyhow::Result<Vec<ImportConfig>> {
    let dataset = session.dataset(root);
    if let Some(path) = explicit {
        let tsconfig_path = Some(crate::codebase::ts_resolver::normalize_path(
            &no_mistakes_invocation::RepoPath::resolve_native_path(root, path),
        ));
        let selected = dataset.tsconfig_with_emit(Some(path))?;
        return Ok(files
            .map(|_| ImportConfig {
                tsconfig_path: tsconfig_path.clone(),
                resolution: (*selected).clone(),
                roles: selected.1.clone(),
            })
            .collect());
    }
    let catalog = crate::codebase::ts_resolver::CatalogBuilder::competing_importer_projects(
        root,
        files.clone(),
        visible,
        dataset.sources_for(root).as_ref(),
        &dataset.workspace(),
    );
    Ok(files
        .map(|file| {
            let tsconfig_path =
                crate::codebase::ts_resolver::find_tsconfig_from_normalized_visible(file, visible);
            let resolution = dataset.nearest_config(file, visible);
            let roles = catalog
                .as_ref()
                .and_then(|projects| projects.emit_for(file))
                .unwrap_or(&resolution.1)
                .clone();
            ImportConfig {
                tsconfig_path,
                resolution,
                roles,
            }
        })
        .collect())
}

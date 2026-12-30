use crate::codebase::analysis_dataset::ConfigWithEmit;
use crate::codebase::analysis_session::AnalysisSession;
use std::path::Path;

pub(super) struct ImportConfig {
    pub(super) resolution: ConfigWithEmit,
    pub(super) roles: crate::codebase::ts_resolver::EmitOptions,
}

/// Resolve aliases, modes and conditions as before, even for excluded files.
/// Only role labels use the owning project's emit options.
/// An explicit configuration is authoritative, even when ignored by Git.
pub(super) fn import_configs<'a>(
    root: &Path,
    session: &AnalysisSession,
    explicit: Option<&Path>,
    files: impl Iterator<Item = &'a Path>,
    visible: &crate::fx::PathSet,
) -> anyhow::Result<Vec<ImportConfig>> {
    let dataset = session.dataset(root);
    if let Some(path) = explicit {
        let selected = dataset.tsconfig_with_emit(Some(path))?;
        return Ok(files
            .map(|_| ImportConfig {
                resolution: (*selected).clone(),
                roles: selected.1.clone(),
            })
            .collect());
    }
    let mut paths: Vec<_> = visible.iter().cloned().collect();
    crate::codebase::ts_source::sort_os_str_paths(&mut paths);
    let catalog = crate::codebase::ts_resolver::CatalogBuilder::new(
        root,
        &[],
        &paths,
        Some(dataset.sources_for(root).as_ref()),
        Some(&dataset.workspace()),
    )
    .with_visible_covering_ownership()
    .build();
    Ok(files
        .map(|file| ImportConfig {
            resolution: dataset.nearest_config(file, visible),
            roles: dataset.importer_config(file, visible, &catalog).1,
        })
        .collect())
}

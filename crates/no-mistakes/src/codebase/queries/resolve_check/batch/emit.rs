use crate::codebase::analysis_dataset::ConfigWithEmit;
use crate::codebase::analysis_session::AnalysisSession;
use std::path::Path;

/// Use the owning configuration for alias and emit decisions.
/// An explicit configuration is authoritative, even when ignored by Git.
pub(super) fn import_configs<'a>(
    root: &Path,
    session: &AnalysisSession,
    explicit: Option<&Path>,
    files: impl Iterator<Item = &'a Path>,
    visible: &crate::fx::PathSet,
) -> anyhow::Result<Vec<ConfigWithEmit>> {
    let dataset = session.dataset(root);
    if let Some(path) = explicit {
        let selected = dataset.tsconfig_with_emit(Some(path))?;
        return Ok(files.map(|_| (*selected).clone()).collect());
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
        .map(|file| dataset.importer_config(file, visible, &catalog))
        .collect())
}

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::{find_tsconfig_from_normalized_visible, TsConfig};
use std::path::Path;
use std::sync::Arc;

/// Use the same nearest visible configuration for alias and emit decisions.
/// An explicit configuration is authoritative, even when ignored by Git.
pub(super) fn import_configs<'a>(
    root: &Path,
    session: &AnalysisSession,
    explicit: Option<&Path>,
    files: impl Iterator<Item = &'a Path>,
    visible: &crate::fx::PathSet,
) -> anyhow::Result<Vec<(Arc<TsConfig>, crate::codebase::ts_resolver::EmitOptions)>> {
    let dataset = session.dataset(root);
    if let Some(path) = explicit {
        let selected = dataset.tsconfig_with_emit(Some(path))?;
        return Ok(files.map(|_| (*selected).clone()).collect());
    }
    Ok(files
        .map(|file| {
            let nearest = find_tsconfig_from_normalized_visible(file, visible);
            if let Some(ref path) = nearest {
                if let Ok(selected) = dataset.tsconfig_with_emit(Some(path)) {
                    return (*selected).clone();
                }
            }
            let dir = if nearest.is_some() { root } else { file };
            let config = TsConfig {
                dir: dir.to_owned(),
                paths_dir: dir.to_owned(),
                ..Default::default()
            };
            (Arc::new(config), Default::default())
        })
        .collect())
}

use super::{Arc, Path, PathBuf, SourceStore, TsConfig, TsConfigCatalog};

pub(super) fn catalog(
    root: &Path,
    tsconfig: &TsConfig,
    tsconfig_path: Option<&Path>,
    roots: &[PathBuf],
    visible: &[PathBuf],
    sources: &Arc<SourceStore>,
) -> Arc<TsConfigCatalog> {
    Arc::new(if let Some(path) = tsconfig_path {
        let path = no_mistakes_core::config::resolve(root, path);
        TsConfigCatalog::forced(
            root,
            tsconfig.clone(),
            Some(no_mistakes_core::codebase::ts_resolver::normalize_path(
                &path,
            )),
        )
    } else {
        TsConfigCatalog::from_visible_and_sources(root, roots, visible, sources)
    })
}

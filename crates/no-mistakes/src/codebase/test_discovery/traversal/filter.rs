use super::{NoMistakesConfig, Path, PathBuf, TestFileFilter};

pub(crate) fn new_test_filter(root: &Path, config: &NoMistakesConfig) -> TestFileFilter {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
    super::super::check_test_filter(root, config, &snapshot)
}

pub(crate) fn test_filter_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> TestFileFilter {
    let tsconfig = super::super::resolve_tsconfig_lossy(root, visible_paths);
    let projects =
        super::super::filters_with_sources(root, config, visible_paths, &tsconfig, sources);
    TestFileFilter::from_prepared_projects(root, config, visible_paths, projects)
}

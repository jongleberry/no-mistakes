use super::{NoMistakesConfig, Path, PathBuf, TestFileFilter};
use crate::codebase::rules::test_no_unmocked_dynamic_imports::config as dynamic_config;

pub(crate) fn new_test_filter(root: &Path, config: &NoMistakesConfig) -> TestFileFilter {
    TestFileFilter::with_filters(
        dynamic_config::runner_test_filter(root, config).ok(),
        super::super::project_filters(root, config),
    )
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
    TestFileFilter::with_filters(
        dynamic_config::runner_test_filter_from_visible(root, config, visible_paths).ok(),
        projects,
    )
}

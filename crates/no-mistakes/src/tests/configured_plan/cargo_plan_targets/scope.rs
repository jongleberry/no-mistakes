use super::{DepGraph, NoMistakesConfig, Path, PathSet};

pub(super) fn configured_package_dirs(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
) -> PathSet {
    if config.tests.rust.packages.is_empty() {
        return graph
            .rust_test_facts()
            .workspace_deps
            .packages
            .keys()
            .cloned()
            .collect();
    }
    config
        .tests
        .rust
        .packages
        .iter()
        .map(|dir| {
            no_mistakes::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(dir),
            ))
        })
        .collect()
}

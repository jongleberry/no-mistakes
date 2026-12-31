use super::{DepGraph, NoMistakesConfig, Path, PathSet};

pub fn configured_package_dirs(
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
            no_mistakes_core::codebase::ts_resolver::normalize_path(&no_mistakes_core::config::resolve(
                root,
                Path::new(dir),
            ))
        })
        .collect()
}

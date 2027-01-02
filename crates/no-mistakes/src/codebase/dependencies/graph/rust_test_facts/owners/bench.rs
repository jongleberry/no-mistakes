use super::super::{Package, WorkspaceDepGraph};
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub(in super::super) fn is_non_test_bench_target(
    path: &Path,
    owner: &Path,
    packages: &FxHashMap<PathBuf, Package>,
    graph: &WorkspaceDepGraph,
    failed_manifests_empty: bool,
) -> bool {
    if !failed_manifests_empty {
        return false;
    }
    let Some(pkg) = packages.get(owner) else {
        return false;
    };
    if !pkg.is_non_test_bench_root(path, owner) {
        return false;
    }
    if graph.packages.get(owner).is_some_and(|meta| {
        meta.targets.iter().any(|target| target.entry == path)
            || meta.build_script.as_deref() == Some(path)
    }) {
        return false;
    }
    true
}

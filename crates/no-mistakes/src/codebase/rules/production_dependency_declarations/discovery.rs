//! Manual `package.json` discovery and file-to-package ownership, kept
//! separate from `scan.rs`'s orchestration for the 200-line source cap.

use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::workspaces::WorkspaceMap;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The nearest workspace package (by ancestor directory) owning each file,
/// for files that have one.
pub(super) fn compute_owners(
    workspace: &WorkspaceMap,
    files: &[PathBuf],
) -> HashMap<PathBuf, PathBuf> {
    owners_from_dirs(workspace.packages.iter().map(|p| p.dir.as_path()), files)
}

fn owners_from_dirs<'a>(
    dirs: impl Iterator<Item = &'a Path>,
    files: &[PathBuf],
) -> HashMap<PathBuf, PathBuf> {
    // Only the normalized owner path is observable here. Duplicate manifests
    // keep their original resolution order in the manual workspace itself.
    let packages: crate::fx::FxHashSet<_> = dirs.map(normalize_path).collect();
    files
        .iter()
        .filter_map(|file| {
            let file = normalize_path(file);
            let owner = file
                .ancestors()
                .find_map(|dir| packages.get(&normalize_path(dir)))?;
            Some((file, owner.clone()))
        })
        .collect()
}

pub(super) fn nearest_package_dir(workspace: &WorkspaceMap, file: &Path) -> Option<PathBuf> {
    file.ancestors().find_map(|dir| {
        workspace
            .package_by_dir(dir)
            .map(|package| normalize_path(&package.dir))
    })
}

/// Invert `owners` into package dir -> its owned files, for reachability
/// closure membership checks.
pub(super) fn group_by_package(
    owners: &HashMap<PathBuf, PathBuf>,
) -> HashMap<PathBuf, HashSet<PathBuf>> {
    let mut grouped: HashMap<PathBuf, HashSet<PathBuf>> = HashMap::new();
    for (file, dir) in owners {
        grouped.entry(dir.clone()).or_default().insert(file.clone());
    }
    grouped
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

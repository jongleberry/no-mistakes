//! Which crates a package can use code from. A name edge leaves a package only
//! for one of these, so a set that is too small would lose true edges. Anything
//! the loaded manifests cannot prove makes the answer unknown.
use super::super::manifests::workspace_deps::parse::{dep_entries_in, find_workspace_root};
use super::super::manifests::workspace_deps::parse::{parse_ws_dep, resolve_dep_dirs};
use super::super::manifests::workspace_deps_resolve::WorkspaceResolution;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

/// Cargo still reads the underscore spellings in editions before 2024.
const SECTIONS: [&str; 5] = [
    "dependencies",
    "dev-dependencies",
    "build-dependencies",
    "dev_dependencies",
    "build_dependencies",
];

pub(super) struct Reach<'a> {
    pub(super) raw: &'a FxHashMap<PathBuf, toml::Value>,
    pub(super) resolution: &'a WorkspaceResolution,
    pub(super) failed_manifests: &'a PathSet,
}

impl Reach<'_> {
    /// Every package directory in the dependency closure of `dir`, or `None`
    /// when a manifest on the way was not loaded or an override can redirect it.
    pub(super) fn from(&self, dir: &Path) -> Option<PathSet> {
        // Only the workspace root's `[patch]` and `[replace]` apply to a build.
        let root = self.workspace_root(dir, self.raw.get(dir)?);
        let overrides = self.raw.get(&root)?;
        let unread_above = self.failed_manifests.iter().any(|manifest| {
            manifest
                .parent()
                .is_some_and(|above| dir.starts_with(above))
        });
        if unread_above || overrides.get("patch").is_some() || overrides.get("replace").is_some() {
            return None;
        }
        let mut reached = PathSet::default();
        let mut queue = vec![dir.to_path_buf()];
        while let Some(current) = queue.pop() {
            for next in self.direct(&current)? {
                if next != dir && reached.insert(next.clone()) {
                    queue.push(next);
                }
            }
        }
        Some(reached)
    }

    fn workspace_root(&self, dir: &Path, manifest: &toml::Value) -> PathBuf {
        let resolution = self.resolution;
        let manifests = &resolution.ws_manifests;
        find_workspace_root(dir, manifest, manifests, &resolution.ws_excludes)
            .unwrap_or_else(|| dir.to_path_buf())
    }

    /// The local packages that the manifest in `dir` depends on.
    fn direct(&self, dir: &Path) -> Option<Vec<PathBuf>> {
        let manifest = self.raw.get(dir)?;
        let root = self.workspace_root(dir, manifest);
        let inherited = self.resolution.ws_deps.get(&root);
        let excluded = self.resolution.ws_excludes.get(&root);
        let excluded = excluded.map(|set| (root.as_path(), set));
        let mut targets = Vec::new();
        for (alias, spec) in dep_entries_in(manifest, &SECTIONS) {
            if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                let declared = parse_ws_dep(dir, spec).package;
                inherited?.get(declared.as_deref().unwrap_or(alias))?;
            }
            targets.extend(resolve_dep_dirs(
                dir,
                alias,
                spec,
                inherited,
                None,
                &self.resolution.name_to_dir,
                excluded,
            ));
        }
        Some(targets)
    }
}

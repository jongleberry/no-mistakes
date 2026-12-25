//! Which crates a package can use code from. A name edge leaves a package only
//! for one of these, so a set that is too small would lose true edges. Anything
//! the manifests cannot prove makes the answer unknown.
use super::super::manifests::workspace_deps::parse::{dep_entries_in, find_workspace_root};
use super::super::manifests::workspace_deps::parse::{parse_ws_dep, resolve_dep_dirs};
use super::super::manifests::workspace_deps_resolve::WorkspaceResolution;
use super::load::OtherManifests;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, PathSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Cargo still reads the underscore spellings in editions before 2024.
const SECTIONS: [&str; 5] = [
    "dependencies",
    "dev-dependencies",
    "build-dependencies",
    "dev_dependencies",
    "build_dependencies",
];

/// The manifests to prove a closure with.
pub(crate) struct Closures {
    pub(super) root: PathBuf,
    pub(super) others: OtherManifests,
    pub(super) raw: FxHashMap<PathBuf, toml::Value>,
    pub(super) failed: PathSet,
}

impl Closures {
    pub(crate) fn of(&self, dirs: &[&PathBuf]) -> FxHashMap<PathBuf, PathSet> {
        let (raw, failed) = (self.raw.clone(), self.failed.clone());
        closures(&self.root, dirs, &self.others, raw, failed)
    }
}

/// The dependency closure of each of `dirs`, where it can be proven. A
/// dependency need not be a listed package, so the walk takes each manifest it
/// meets from `others`. What it takes there only widens closures.
fn closures(
    root: &Path,
    dirs: &[&PathBuf],
    others: &OtherManifests,
    mut raw: FxHashMap<PathBuf, toml::Value>,
    mut failed: PathSet,
) -> FxHashMap<PathBuf, PathSet> {
    let mut attempted = PathSet::default();
    loop {
        let resolution = WorkspaceResolution::build(&raw);
        let reach = Reach {
            raw: &raw,
            resolution: &resolution,
            failed_manifests: &failed,
        };
        let mut unread = BTreeSet::new();
        let found = dirs
            .iter()
            .filter_map(|dir| Some(((*dir).clone(), reach.from(dir, &mut unread)?)))
            .collect();
        // A crate's workspace root sits above it, so read those manifests too.
        let mut queue: Vec<PathBuf> = unread
            .iter()
            .flat_map(|dir| dir.ancestors().take_while(|above| above.starts_with(root)))
            .map(|above| above.join("Cargo.toml"))
            .collect();
        let mut learned = false;
        while let Some(path) = queue.pop() {
            let Some(dir) = path.parent() else {
                continue;
            };
            if raw.contains_key(dir) || !attempted.insert(path.clone()) {
                continue;
            }
            if others.1.contains(&path) {
                failed.insert(path);
                learned = true;
                continue;
            }
            let Some(manifest) = others.0.get(dir).cloned() else {
                continue;
            };
            learned = true;
            let package = manifest.get("package");
            if let Some(rel) = package.and_then(|table| table.get("workspace")?.as_str()) {
                queue.push(normalize_path(&dir.join(rel)).join("Cargo.toml"));
            }
            raw.insert(dir.to_path_buf(), manifest);
        }
        if !learned {
            return found;
        }
    }
}

struct Reach<'a> {
    raw: &'a FxHashMap<PathBuf, toml::Value>,
    resolution: &'a WorkspaceResolution,
    failed_manifests: &'a PathSet,
}

impl Reach<'_> {
    /// Every package directory in the dependency closure of `dir`, or `None`
    /// when a manifest on the way is not known or an override can redirect it.
    /// `unread` collects the directories whose manifest is still needed.
    fn from(&self, dir: &Path, unread: &mut BTreeSet<PathBuf>) -> Option<PathSet> {
        // Only the workspace root's `[patch]` and `[replace]` apply to a build.
        let Some(manifest) = self.raw.get(dir) else {
            unread.insert(dir.to_path_buf());
            return None;
        };
        let root = self.workspace_root(dir, manifest);
        let overrides = self.raw.get(&root)?;
        if overrides.get("patch").is_some() || overrides.get("replace").is_some() {
            return None;
        }
        let mut proven = true;
        let mut reached = PathSet::default();
        let mut queue = vec![dir.to_path_buf()];
        while let Some(current) = queue.pop() {
            if !self.raw.contains_key(&current) {
                unread.insert(current);
                proven = false;
                continue;
            }
            // A broken manifest above can hide the workspace a crate inherits from.
            let broken_above = self
                .failed_manifests
                .iter()
                .any(|path| path.parent().is_some_and(|at| current.starts_with(at)));
            let Some(targets) = self.direct(&current).filter(|_| !broken_above) else {
                proven = false;
                continue;
            };
            for next in targets {
                if next != dir && reached.insert(next.clone()) {
                    queue.push(next);
                }
            }
        }
        proven.then_some(reached)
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

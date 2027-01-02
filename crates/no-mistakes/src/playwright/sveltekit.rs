use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes_playwright::sveltekit::{classify_route_file, SvelteKitConfig};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "sveltekit/detect.rs"]
mod detect;

#[derive(Clone, Debug)]
pub struct DetectedSvelteKitApp {
    pub package_root: PathBuf,
    pub config_path: Option<PathBuf>,
    pub config: SvelteKitConfig,
    pub routes_dir: PathBuf,
    pub routes_unreadable: bool,
}

impl DetectedSvelteKitApp {
    /// Frontend root relative to `root`: `package_root` when routes are
    /// unreadable, otherwise `routes_dir`, or `"."` when the relative path is
    /// empty.
    pub fn frontend_root(&self, root: &Path) -> String {
        let target = if self.routes_unreadable {
            &self.package_root
        } else {
            &self.routes_dir
        };
        let rel = crate::codebase::ts_source::relative_slash_path(root, target);
        if rel.is_empty() {
            ".".to_string()
        } else {
            rel
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DetectedSvelteKitWorkspace {
    pub apps: Vec<DetectedSvelteKitApp>,
    pub(crate) package_dirs: Vec<PathBuf>,
}

impl DetectedSvelteKitWorkspace {
    pub(crate) fn nearest_package_dir(&self, path: &Path) -> Option<&Path> {
        self.package_dirs
            .iter()
            .filter(|dir| path.starts_with(dir.as_path()))
            .max_by_key(|dir| dir.components().count())
            .map(PathBuf::as_path)
    }

    pub fn app_for_frontend_root(&self, frontend_root: &Path) -> Option<DetectedSvelteKitApp> {
        let target = normalize_path(frontend_root);
        let nearest = self.nearest_package_dir(&target);
        let belongs_to_nearest = |app: &DetectedSvelteKitApp| {
            nearest.is_none_or(|pkg| app.package_root.as_path() == pkg)
        };
        if let Some(app) = self
            .apps
            .iter()
            .find(|app| app.routes_dir == target && belongs_to_nearest(app))
        {
            return Some(app.clone());
        }
        if let Some(app) = self
            .apps
            .iter()
            .find(|app| app.package_root == target && belongs_to_nearest(app))
        {
            return Some(app.clone());
        }
        self.apps
            .iter()
            .filter(|app| target.starts_with(&app.package_root) && belongs_to_nearest(app))
            .max_by_key(|app| app.package_root.components().count())
            .cloned()
            .map(|mut app| {
                if !app.routes_unreadable {
                    app.routes_dir = target;
                }
                app
            })
    }
}

pub fn detect_sveltekit_workspace(
    root: &Path,
    snapshot: &VisiblePathSnapshot,
    facts: Option<&dyn TsFactLookup>,
) -> Arc<DetectedSvelteKitWorkspace> {
    snapshot.sveltekit_workspace_for(root, || {
        let paths = snapshot.paths_for(root);
        let sources = snapshot.source_store_for(root);
        detect::detect_from_paths_and_sources(&paths, &sources, facts)
    })
}

pub(crate) fn detect_app_for_frontend_root(
    root: &Path,
    frontend_root: &Path,
    snapshot: &VisiblePathSnapshot,
    facts: Option<&dyn TsFactLookup>,
) -> Option<DetectedSvelteKitApp> {
    detect_sveltekit_workspace(root, snapshot, facts).app_for_frontend_root(frontend_root)
}

pub fn component_route_seeds_for_snapshot(
    root: &Path,
    all_files: &[PathBuf],
    snapshot: &VisiblePathSnapshot,
) -> Vec<PathBuf> {
    if !has_plus_svelte(all_files) {
        return Vec::new();
    }
    let workspace = detect_sveltekit_workspace(root, snapshot, None);
    component_route_seeds_for_workspace(all_files, &workspace)
}

pub(crate) fn component_route_seeds_for_workspace(
    all_files: &[PathBuf],
    workspace: &DetectedSvelteKitWorkspace,
) -> Vec<PathBuf> {
    if !has_plus_svelte(all_files) {
        return Vec::new();
    }
    let mut seeds = Vec::new();
    for app in &workspace.apps {
        let scope = if app.routes_unreadable {
            &app.package_root
        } else {
            &app.routes_dir
        };
        for file in all_files {
            if !file.starts_with(scope) {
                continue;
            }
            if app.routes_unreadable
                && workspace
                    .nearest_package_dir(file)
                    .is_some_and(|pkg| pkg != app.package_root.as_path())
            {
                continue;
            }
            let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !crate::codebase::ts_source::is_component(file) {
                continue;
            }
            if classify_route_file(name, &app.config).is_some_and(|k| k.is_component()) {
                seeds.push(file.clone());
            }
        }
    }
    seeds.sort();
    seeds.dedup();
    seeds
}

fn has_plus_svelte(all_files: &[PathBuf]) -> bool {
    all_files.iter().any(|path| {
        crate::codebase::ts_source::is_component(path)
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('+'))
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "sveltekit_tests.rs"]
mod tests;

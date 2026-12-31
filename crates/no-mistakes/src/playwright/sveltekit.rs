use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_playwright::sveltekit::{
    self, classify_route_file, is_config_file, SvelteKitConfig,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(crate) struct DetectedSvelteKitApp {
    pub(crate) package_root: PathBuf,
    pub(crate) config_path: Option<PathBuf>,
    pub(crate) config: SvelteKitConfig,
    pub(crate) routes_dir: PathBuf,
    pub(crate) routes_unreadable: bool,
}

pub(crate) fn detect_sveltekit_apps(
    root: &Path,
    snapshot: &VisiblePathSnapshot,
    facts: Option<&dyn TsFactLookup>,
) -> Vec<DetectedSvelteKitApp> {
    let paths = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    detect_from_paths_and_sources(&paths, &sources, facts)
}

pub(crate) fn detect_from_paths_and_sources(
    paths: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&dyn TsFactLookup>,
) -> Vec<DetectedSvelteKitApp> {
    let mut packages: BTreeSet<PathBuf> = BTreeSet::new();
    let mut configs: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut has_plus_files: BTreeSet<PathBuf> = BTreeSet::new();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "package.json" {
            let is_kit = dependency_entries_from_source_store(path, ALL_DEPENDENCY_FIELDS, sources)
                .iter()
                .any(|dep| dep.name == "@sveltejs/kit");
            if is_kit {
                if let Some(parent) = path.parent() {
                    packages.insert(normalize_path(parent));
                }
            }
        } else if is_config_file(path) {
            if let Some(parent) = path.parent() {
                configs
                    .entry(normalize_path(parent))
                    .or_insert_with(|| path.clone());
            }
        } else if name.starts_with('+')
            && (name.starts_with("+page")
                || name.starts_with("+layout")
                || name.starts_with("+server")
                || name.starts_with("+error"))
        {
            if let Some(parent) = path.parent() {
                has_plus_files.insert(normalize_path(parent));
            }
        }
    }
    if packages.is_empty() && configs.is_empty() {
        return Vec::new();
    }
    let mut candidates = packages.clone();
    candidates.extend(configs.keys().cloned());
    let mut apps = Vec::new();
    for pkg in candidates {
        let config_path = configs.get(&pkg).cloned();
        let config = config_path
            .as_deref()
            .map(|cfg| read_config(cfg, sources, facts))
            .unwrap_or_default();
        let include = packages.contains(&pkg)
            || config.has_kit
            || (config.unreadable_config.is_some()
                && has_plus_files.iter().any(|dir| dir.starts_with(&pkg)));
        if !include {
            continue;
        }
        let (routes_dir, routes_unreadable) = match config.effective_routes_dir() {
            Some(rel) => (normalize_path(&pkg.join(rel)), false),
            None => (
                normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                    &pkg,
                    "src/routes",
                )),
                true,
            ),
        };
        apps.push(DetectedSvelteKitApp {
            package_root: pkg,
            config_path,
            config,
            routes_dir,
            routes_unreadable,
        });
    }
    apps
}

pub(crate) fn detect_app_for_frontend_root(
    root: &Path,
    frontend_root: &Path,
    snapshot: &VisiblePathSnapshot,
    facts: Option<&dyn TsFactLookup>,
) -> Option<DetectedSvelteKitApp> {
    let target = normalize_path(frontend_root);
    let apps = detect_sveltekit_apps(root, snapshot, facts);
    if let Some(app) = apps.iter().find(|app| app.routes_dir == target) {
        return Some(app.clone());
    }
    if let Some(app) = apps
        .iter()
        .find(|app| app.routes_unreadable && app.package_root == target)
    {
        return Some(app.clone());
    }
    apps.into_iter()
        .filter(|app| target.starts_with(&app.package_root) && !target.ends_with("app"))
        .max_by_key(|app| app.package_root.components().count())
        .map(|mut app| {
            if !app.routes_unreadable {
                app.routes_dir = target;
            }
            app
        })
}

pub(crate) fn component_route_seeds(all_files: &[PathBuf], sources: &SourceStore) -> Vec<PathBuf> {
    let any_plus_svelte = all_files.iter().any(|path| {
        path.extension().and_then(|e| e.to_str()) == Some("svelte")
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('+'))
    });
    if !any_plus_svelte {
        return Vec::new();
    }
    let apps = detect_from_paths_and_sources(all_files, sources, None);
    let mut seeds = Vec::new();
    for app in &apps {
        let scope = if app.routes_unreadable {
            &app.package_root
        } else {
            &app.routes_dir
        };
        for file in all_files {
            if !file.starts_with(scope) {
                continue;
            }
            let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if classify_route_file(name, &app.config).is_some_and(|k| k.is_component()) {
                seeds.push(file.clone());
            }
        }
    }
    seeds.sort();
    seeds.dedup();
    seeds
}

fn read_config(
    path: &Path,
    sources: &SourceStore,
    facts: Option<&dyn TsFactLookup>,
) -> SvelteKitConfig {
    if let Some(cfg) = facts
        .and_then(|f| f.get_ts_facts(path))
        .and_then(|entry| entry.sveltekit_config.as_deref())
    {
        return cfg.clone();
    }
    let source = match sources.read_source_path(path) {
        Ok(source) => source,
        Err(error) => {
            return SvelteKitConfig::unreadable_parse(1)
                .with_unreadable_reason(format!("failed to read {}: {error}", path.display()));
        }
    };
    crate::ast::with_program(path, &source, |program, text| {
        sveltekit::config::parse_config_from_program(program, text)
    })
    .unwrap_or_else(|_| SvelteKitConfig::unreadable_parse(1))
}

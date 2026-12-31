use super::{DetectedSvelteKitApp, DetectedSvelteKitWorkspace};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_playwright::sveltekit::{self, is_config_file, SvelteKitConfig};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

struct ScannedPaths<'a> {
    manifests: Vec<&'a Path>,
    package_dirs: Vec<PathBuf>,
    configs: BTreeMap<PathBuf, PathBuf>,
    plus_dirs: BTreeSet<PathBuf>,
}

pub(crate) fn detect_from_paths_and_sources(
    paths: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&dyn TsFactLookup>,
) -> DetectedSvelteKitWorkspace {
    let scanned = scan_candidates(paths);
    // Avoid reading package.json manifests when the repo has neither a
    // SvelteKit config nor any `+` route file.
    if scanned.configs.is_empty() && scanned.plus_dirs.is_empty() {
        return DetectedSvelteKitWorkspace {
            apps: Vec::new(),
            package_dirs: scanned.package_dirs,
        };
    }
    let kit_packages = collect_kit_packages(&scanned.manifests, sources);
    let mut candidates = kit_packages.clone();
    candidates.extend(scanned.configs.keys().cloned());
    let apps = candidates
        .into_iter()
        .filter_map(|pkg| {
            let has_kit_dep = kit_packages.contains(&pkg);
            build_detected_app(pkg, has_kit_dep, &scanned, sources, facts)
        })
        .collect();
    DetectedSvelteKitWorkspace {
        apps,
        package_dirs: scanned.package_dirs,
    }
}

fn scan_candidates(paths: &[PathBuf]) -> ScannedPaths<'_> {
    let mut manifests = Vec::new();
    let mut package_dirs = BTreeSet::new();
    let mut configs = BTreeMap::new();
    let mut plus_dirs = BTreeSet::new();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(parent) = path.parent() else {
            continue;
        };
        if name == "package.json" {
            package_dirs.insert(normalize_path(parent));
            manifests.push(path.as_path());
        } else if is_config_file(path) {
            configs
                .entry(normalize_path(parent))
                .or_insert_with(|| path.clone());
        } else if is_sveltekit_route_filename(name) {
            plus_dirs.insert(normalize_path(parent));
        }
    }
    ScannedPaths {
        manifests,
        package_dirs: package_dirs.into_iter().collect(),
        configs,
        plus_dirs,
    }
}

fn is_sveltekit_route_filename(name: &str) -> bool {
    name.starts_with("+page")
        || name.starts_with("+layout")
        || name.starts_with("+server")
        || name.starts_with("+error")
}

fn collect_kit_packages(manifests: &[&Path], sources: &SourceStore) -> BTreeSet<PathBuf> {
    let mut kit_packages = BTreeSet::new();
    for path in manifests {
        let Some(parent) = path.parent() else {
            continue;
        };
        let is_kit = dependency_entries_from_source_store(path, ALL_DEPENDENCY_FIELDS, sources)
            .iter()
            .any(|dep| dep.name == "@sveltejs/kit");
        if is_kit {
            kit_packages.insert(normalize_path(parent));
        }
    }
    kit_packages
}

fn build_detected_app(
    pkg: PathBuf,
    has_kit_dep: bool,
    scanned: &ScannedPaths<'_>,
    sources: &SourceStore,
    facts: Option<&dyn TsFactLookup>,
) -> Option<DetectedSvelteKitApp> {
    let config_path = scanned.configs.get(&pkg).cloned();
    let config = config_path
        .as_deref()
        .map(|cfg| read_config(cfg, sources, facts))
        .unwrap_or_default();
    let unreadable_with_routes = config.unreadable_config.is_some()
        && scanned.plus_dirs.iter().any(|dir| dir.starts_with(&pkg));
    if !has_kit_dep && !config.has_kit && !unreadable_with_routes {
        return None;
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
    Some(DetectedSvelteKitApp {
        package_root: pkg,
        config_path,
        config,
        routes_dir,
        routes_unreadable,
    })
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

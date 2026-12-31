use super::{DetectedSvelteKitApp, DetectedSvelteKitWorkspace};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_playwright::sveltekit::{self, is_config_file, SvelteKitConfig};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) fn detect_from_paths_and_sources(
    paths: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&dyn TsFactLookup>,
) -> DetectedSvelteKitWorkspace {
    let mut package_json_paths: Vec<&Path> = Vec::new();
    let mut package_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut kit_packages: BTreeSet<PathBuf> = BTreeSet::new();
    let mut configs: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut has_plus_files: BTreeSet<PathBuf> = BTreeSet::new();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "package.json" {
            let Some(parent) = path.parent() else {
                continue;
            };
            package_dirs.insert(normalize_path(parent));
            package_json_paths.push(path);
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
    // Avoid reading package.json manifests when the repo has neither a
    // SvelteKit config nor any `+` route file.
    if configs.is_empty() && has_plus_files.is_empty() {
        return DetectedSvelteKitWorkspace {
            apps: Vec::new(),
            package_dirs: package_dirs.into_iter().collect(),
        };
    }
    for path in package_json_paths {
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
    if kit_packages.is_empty() && configs.is_empty() {
        return DetectedSvelteKitWorkspace {
            apps: Vec::new(),
            package_dirs: package_dirs.into_iter().collect(),
        };
    }
    let mut candidates = kit_packages.clone();
    candidates.extend(configs.keys().cloned());
    let mut apps = Vec::new();
    for pkg in candidates {
        let config_path = configs.get(&pkg).cloned();
        let config = config_path
            .as_deref()
            .map(|cfg| read_config(cfg, sources, facts))
            .unwrap_or_default();
        let include = kit_packages.contains(&pkg)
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
    DetectedSvelteKitWorkspace {
        apps,
        package_dirs: package_dirs.into_iter().collect(),
    }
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

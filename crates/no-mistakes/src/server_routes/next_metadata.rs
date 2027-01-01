use std::path::{Path, PathBuf};

use crate::codebase::config::NEXT_CONFIG_NAMES;
use crate::server_routes::model::{FileFacts, RouteSite};
use crate::server_routes::types::Framework;
use globset::GlobSet;
use no_mistakes_invocation::RepoPath;
use no_mistakes_playwright::analysis::context::AppMount;
use no_mistakes_playwright::next_metadata::collect_metadata_routes;
use no_mistakes_ts_facts::path_norm::normalize_path;

#[derive(Debug, Clone)]
pub(crate) struct MetadataApp {
    pub(crate) package_root: PathBuf,
    pub(crate) route_root: PathBuf,
}

pub(crate) fn metadata_apps(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<MetadataApp> {
    let mut apps = crate::config::v2::frontend_apps_lenient(root, config, visible_paths)
        .into_iter()
        .filter_map(|app| {
            if app.route_root == app.root {
                return None;
            }
            Some(MetadataApp {
                package_root: normalize_path(&RepoPath::resolve_os_path(root, &app.root)),
                route_root: normalize_path(&RepoPath::resolve_os_path(root, &app.route_root)),
            })
        })
        .collect::<Vec<_>>();
    if let Some(frontend_root) = &config.tests.playwright.frontend_root {
        let route_root = normalize_path(&RepoPath::resolve_os_path(root, frontend_root));
        if !apps.iter().any(|app| app.route_root == route_root) {
            apps.push(MetadataApp {
                package_root: package_root_for_app(root, &route_root),
                route_root,
            });
        }
    }
    apps.retain(|app| app.route_root.file_name().is_some_and(|name| name == "app"));
    apps.sort_by(|a, b| a.route_root.cmp(&b.route_root));
    apps.dedup_by(|a, b| a.route_root == b.route_root);
    apps
}

fn package_root_for_app(root: &Path, route_root: &Path) -> PathBuf {
    let parent = route_root.parent().filter(|_| route_root.ends_with("app"));
    let package = parent.and_then(|parent| {
        parent
            .parent()
            .filter(|_| parent.ends_with("src"))
            .or(Some(parent))
    });
    normalize_path(package.unwrap_or(root))
}

pub(crate) fn metadata_scan(apps: &[MetadataApp], visible_paths: &[PathBuf]) -> bool {
    apps.iter().any(|app| {
        !collect_metadata_routes(&app.route_root, visible_paths, |_, _| false).is_empty()
    })
}

pub(crate) fn merge_prepared_next_metadata_facts(
    prepared: &super::graph::PreparedServerAnalysis,
    facts: &mut std::collections::HashMap<PathBuf, FileFacts>,
    cli_filter: Option<&GlobSet>,
) {
    let Some(config) = prepared.config.as_ref() else {
        return;
    };
    let root = &prepared.root;
    let snapshot = prepared.session.visible_paths(root);
    let visible_paths = snapshot.paths_for(root);
    let apps = metadata_apps(root, config, &visible_paths);
    merge_next_metadata_facts(
        root,
        &apps,
        &visible_paths,
        facts,
        |path, export| {
            prepared
                .facts
                .get(path)
                .is_some_and(|facts| facts.next_metadata_exports.has(export))
        },
        |path| {
            prepared.facts.get(path).map(|facts| {
                if facts.parse_error.is_some() {
                    AppMount::Unresolved {
                        file: String::new(),
                        line: 1,
                    }
                } else {
                    facts.next_mount.clone()
                }
            })
        },
        cli_filter,
    );
}

pub(crate) fn merge_next_metadata_facts(
    root: &Path,
    apps: &[MetadataApp],
    visible_paths: &[PathBuf],
    facts: &mut std::collections::HashMap<PathBuf, FileFacts>,
    mut exported: impl FnMut(&Path, &str) -> bool,
    mount_for: impl Fn(&Path) -> Option<AppMount>,
    cli_filter: Option<&GlobSet>,
) {
    for app in apps {
        let mount = metadata_mount(app, visible_paths, &mount_for);
        let mount = mount.as_deref().map_err(|_| ());
        for metadata in collect_metadata_routes(&app.route_root, visible_paths, &mut exported) {
            let relative = metadata.file.strip_prefix(root).unwrap_or(&metadata.file);
            if cli_filter.is_some_and(|filter| !filter.is_match(relative)) {
                continue;
            }
            let entry = facts.entry(metadata.file.clone()).or_default();
            if let Some(export) = metadata.omitted_generated_export {
                entry.diagnostics.push((1, format!(
                    "Unanalyzable Next.js metadata route `{}`: `{export}` generates route ids at runtime; the route is omitted",
                    metadata.path
                )));
                continue;
            }
            let Ok(mount) = mount else {
                entry.diagnostics.push((1, format!(
                    "Unanalyzable Next.js metadata route `{}`: the app basePath cannot be statically resolved; the route is omitted",
                    metadata.path
                )));
                continue;
            };
            let path = super::normalize::join_paths(mount, &metadata.path);
            entry.routes.push(RouteSite {
                file: metadata.file.clone(),
                line: 1,
                binding: "next-metadata".to_string(),
                method: "get".to_string(),
                raw_path: path.clone(),
                path,
                query_params: Vec::new(),
                framework: Framework::Nextjs,
                implicit_head: false,
            });
        }
    }
}

fn metadata_mount(
    app: &MetadataApp,
    visible_paths: &[PathBuf],
    mount_for: &impl Fn(&Path) -> Option<AppMount>,
) -> Result<String, ()> {
    let mut configs = NEXT_CONFIG_NAMES
        .iter()
        .map(|name| normalize_path(&app.package_root.join(name)))
        .filter(|config| {
            visible_paths
                .iter()
                .any(|path| normalize_path(path) == *config)
        });
    let config = configs.next().filter(|_| configs.next().is_none());
    let Some(config) = config else {
        return Ok(String::new());
    };
    match mount_for(&config) {
        Some(AppMount::Known(mount)) => Ok(mount.trim_end_matches('/').to_string()),
        Some(AppMount::Absent) => Ok(String::new()),
        Some(AppMount::Unresolved { .. }) | None => Err(()),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "next_metadata_tests.rs"]
mod tests;

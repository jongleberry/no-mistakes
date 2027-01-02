use super::scope::SeedScopeRequest;
use anyhow::Result;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::PathSet;
use no_mistakes_core::playwright::fsutil::build_config_globset;
use no_mistakes_invocation::RepoPath;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn collect_playwright_scope(
    request: &SeedScopeRequest<'_>,
    include_selectors: bool,
    scoped: &mut Vec<PathBuf>,
) -> Result<()> {
    let playwright = &request.config.tests.playwright;
    let settings_list = request.prepared_graph_config.playwright_settings();
    if settings_list.is_empty() {
        return Ok(());
    }

    let has_frontend_apps = !no_mistakes_core::config::v2::frontend_apps_lenient(
        request.root,
        request.config,
        request.root_visible_paths,
    )
    .is_empty();
    let kit_workspace = no_mistakes_core::playwright::sveltekit::detect_sveltekit_workspace(
        request.root,
        request.visible_paths,
        None,
    );
    let active_routes =
        playwright.frontend_root.is_some() || has_frontend_apps || !kit_workspace.apps.is_empty();

    let normalized_root = normalize_path(request.root);
    let discovery_set: PathSet = request.discovery_files.iter().cloned().collect();
    let mut discovery_std_set: Option<HashSet<PathBuf>> = None;

    for kit in &kit_workspace.apps {
        let std_set =
            discovery_std_set.get_or_insert_with(|| discovery_set.iter().cloned().collect());
        let pkg_json = kit.package_root.join("package.json");
        if discovery_set.contains(&pkg_json) {
            scoped.push(pkg_json);
        }
        if let Some(cfg) = &kit.config_path {
            if discovery_set.contains(cfg) {
                scoped.push(cfg.clone());
            }
        }
        scoped.extend(
            no_mistakes_playwright::sveltekit::collect_root_hooks_and_params(
                &kit.package_root,
                &kit.config,
                std_set,
            ),
        );
        if kit.routes_unreadable {
            let pkg_paths = request.visible_paths.paths_for(&kit.package_root);
            scoped.extend(
                no_mistakes_playwright::sveltekit::collect_all_route_files_under_root(
                    &kit.package_root,
                    &kit.config,
                    &pkg_paths,
                    |p| discovery_set.contains(p),
                ),
            );
        }
    }

    for settings in settings_list {
        let route_dir = normalize_path(&RepoPath::resolve_os_path(
            request.root,
            &settings.frontend_root,
        ));
        if active_routes && route_dir != normalized_root {
            scoped.extend(
                request
                    .discovery_files
                    .iter()
                    .filter(|path| path.starts_with(&route_dir))
                    .cloned(),
            );
        } else {
            let std_set =
                discovery_std_set.get_or_insert_with(|| discovery_set.iter().cloned().collect());
            collect_route_entries_and_boundaries(
                request,
                &route_dir,
                &kit_workspace,
                &discovery_set,
                std_set,
                scoped,
            );
        }

        if include_selectors {
            let include = build_config_globset(&settings.selector_include)?;
            let exclude = build_config_globset(&settings.selector_exclude)?;
            let selector_files = (no_mistakes_core::codebase::playwright_hooks::hooks()
                .selector_source_files)(
                request.root,
                settings,
                &include,
                &exclude,
                settings.selector_include.is_empty(),
                request.visible_paths,
            );
            for path in selector_files {
                let normalized = normalize_path(&path);
                if discovery_set.contains(&normalized) {
                    scoped.push(normalized);
                }
            }
        }
    }

    for source in playwright.route_coverage_sources.iter().chain(
        playwright
            .apps
            .values()
            .flat_map(|binding| binding.route_coverage_sources.iter()),
    ) {
        let include = GlobMatcher::new(&source.include, "routeCoverageSources include")?;
        if !include.is_empty() {
            scoped.extend(
                request
                    .discovery_files
                    .iter()
                    .filter(|path| include.is_match(&relative_slash_path(request.root, path)))
                    .cloned(),
            );
        }
    }
    Ok(())
}

fn collect_route_entries_and_boundaries(
    request: &SeedScopeRequest<'_>,
    route_dir: &Path,
    kit_workspace: &no_mistakes_core::playwright::sveltekit::DetectedSvelteKitWorkspace,
    discovery_set: &PathSet,
    discovery_std_set: &HashSet<PathBuf>,
    scoped: &mut Vec<PathBuf>,
) {
    let route_paths = request.visible_paths.paths_for(route_dir);
    let routes = no_mistakes_core::routes::collect_routes_from_visible_paths(
        route_dir,
        &route_paths,
        &["page"],
    );
    for route in routes {
        let normalized = normalize_path(&route.file);
        if discovery_set.contains(&normalized) {
            scoped.push(normalized.clone());
        }
        scoped.extend(
            no_mistakes_core::playwright::graph::collect_layout_chain_files_from_file_set(
                &normalized,
                route_dir,
                discovery_std_set,
            ),
        );
    }
    if let Some(kit) = kit_workspace.app_for_frontend_root(route_dir) {
        let layout_index = no_mistakes_playwright::sveltekit::SvelteKitLayoutIndex::build(
            &kit.routes_dir,
            &kit.package_root,
            &kit.config,
            discovery_std_set,
        );
        for route in no_mistakes_playwright::sveltekit::collect_routes(
            &kit.routes_dir,
            &kit.config,
            &route_paths,
            |p| discovery_set.contains(p),
        ) {
            let normalized = normalize_path(&route.file);
            scoped.push(normalized.clone());
            scoped.extend(layout_index.collect_for_route(
                &normalized,
                &kit.config,
                discovery_std_set,
            ));
        }
    }
}

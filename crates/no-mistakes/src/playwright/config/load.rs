use super::Settings;
use crate::config::resolve;
use anyhow::Result;
use std::path::{Path, PathBuf};

#[path = "load/helpers.rs"]
pub(super) mod helpers;
pub(super) use helpers::has_v2_playwright_settings;
use helpers::{default_selector_attributes, default_selector_test_excludes};

#[path = "load/loaded_v2.rs"]
mod loaded_v2;

pub(super) fn load_settings_from_visible(
    root: &Path,
    cli_config: Option<&Path>,
    cli_playwright_configs: &[PathBuf],
    cli_project: Option<String>,
    app: Option<String>,
    visible_paths: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> Result<Settings> {
    let resolved = cli_config.map(|path| resolve(root, path));
    if let Some(path) = &resolved {
        if !path.exists() {
            anyhow::bail!("config file does not exist: {}", path.display());
        }
    }
    let config = load_config_from_snapshot(root, resolved.as_deref(), visible_paths)?;
    settings_from_loaded_v2(
        root,
        &config,
        cli_playwright_configs,
        cli_project,
        app,
        visible_paths,
    )
}

fn load_config_from_snapshot(
    root: &Path,
    config: Option<&Path>,
    visible_paths: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> Result<crate::config::v2::NoMistakesConfig> {
    let paths = visible_paths.paths_for(root);
    let sources = visible_paths.source_store_for(root);
    crate::config::v2::load_v2_config_from_source_store(root, config, &paths, &sources)
}

pub(super) fn settings_from_loaded_v2(
    root: &Path,
    config: &crate::config::v2::schema::NoMistakesConfig,
    cli_playwright_configs: &[PathBuf],
    cli_project: Option<String>,
    app: Option<String>,
    visible_paths: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> Result<Settings> {
    loaded_v2::settings_from_loaded_v2(
        root,
        config,
        cli_playwright_configs,
        cli_project,
        app,
        visible_paths,
    )
}

#[doc(hidden)]
pub fn settings_for_test_flow(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    project: Option<String>,
    snapshot: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> Result<Settings> {
    let view = crate::config::v2::ConfigView::new(config);
    let configs = helpers::playwright_configs_from_v2(root, &view, &[], snapshot)?;
    let mut settings = default_settings(configs, project);
    settings
        .test_include
        .clone_from(&config.tests.playwright.test_include);
    settings
        .test_exclude
        .clone_from(&config.tests.playwright.test_exclude);
    Ok(settings)
}

fn settings_from_defaults(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    cli_playwright_configs: &[PathBuf],
    cli_project: Option<String>,
    visible_paths: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> Result<Settings> {
    let view = crate::config::v2::ConfigView::new(config);
    let configs =
        helpers::playwright_configs_from_v2(root, &view, cli_playwright_configs, visible_paths)?;
    let mut settings = default_settings(configs, cli_project);
    // A discovered runner can exercise a Next app without any Playwright
    // settings in YAML. Keep the legacy defaults when ownership is unclear.
    if !settings.playwright_configs.is_empty() {
        let paths = visible_paths.paths_for(root);
        match crate::config::v2::frontend_apps(root, config, &paths) {
            Ok(apps) if apps.len() == 1 => {
                let app = &apps[0];
                if app.route_root != app.root {
                    settings.frontend_root.clone_from(&app.route_root);
                    // Keep selectors scoped to the route tree. Scanning the whole
                    // package would also parse page objects as application code.
                    settings.selector_roots = vec![app.route_root.clone()];
                }
            }
            Ok(apps) if apps.is_empty() => {
                let abs_app = crate::codebase::ts_resolver::normalize_path(
                    &no_mistakes_invocation::RepoPath::resolve_os_path(
                        root,
                        &settings.frontend_root,
                    ),
                );
                let has_default_app = paths.iter().any(|path| {
                    crate::codebase::ts_resolver::normalize_path(path).starts_with(&abs_app)
                });
                let kit_ws = crate::playwright::sveltekit::detect_sveltekit_workspace(
                    root,
                    visible_paths,
                    None,
                );
                if !has_default_app || kit_ws.app_for_frontend_root(&abs_app).is_some() {
                    if let [kit] = kit_ws.apps.as_slice() {
                        let target = if kit.routes_unreadable {
                            &kit.package_root
                        } else {
                            &kit.routes_dir
                        };
                        let rel = crate::codebase::ts_source::relative_slash_path(root, target);
                        settings.frontend_root = if rel.is_empty() { ".".to_string() } else { rel };
                        settings.selector_roots = vec![settings.frontend_root.clone()];
                    }
                }
            }
            _ => {}
        }
    }
    Ok(settings)
}

fn default_settings(playwright_configs: Vec<PathBuf>, cli_project: Option<String>) -> Settings {
    let frontend_root = "app".to_string();
    Settings {
        frontend_root: frontend_root.clone(),
        playwright_configs,
        project: cli_project,
        test_include: Vec::new(),
        test_exclude: Vec::new(),
        ignore_routes: Vec::new(),
        rewrites: Vec::new(),
        navigation_helpers: Vec::new(),
        route_coverage_sources: Vec::new(),
        route_coverage_vitest: Default::default(),
        selector_wrappers: Vec::new(),
        selector_attributes: default_selector_attributes(),
        test_id_attribute_override: None,
        component_selector_attributes: Default::default(),
        html_ids: false,
        selector_roots: vec![frontend_root],
        selector_include: Vec::new(),
        selector_exclude: default_selector_test_excludes()
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect(),
    }
}

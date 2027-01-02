use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::codebase::dependencies::graph::PlaywrightPreparationFailure;
use std::path::Path;

pub(crate) fn prepare_playwright_settings(
    root: &Path,
    plan: GraphBuildPlan,
    config: &crate::config::v2::NoMistakesConfig,
    visible: &crate::codebase::ts_source::VisiblePathSnapshot,
    partial: bool,
) -> anyhow::Result<(
    Vec<crate::codebase::playwright_facts::Settings>,
    Vec<PlaywrightPreparationFailure>,
)> {
    prepare_playwright_settings_with(
        root,
        plan,
        config,
        visible,
        partial,
        |root, config, project| {
            crate::playwright::config::settings_from_loaded_v2(
                root,
                config,
                &[],
                None,
                project,
                visible,
            )
        },
    )
}

fn prepare_playwright_settings_with(
    root: &Path,
    plan: GraphBuildPlan,
    config: &crate::config::v2::NoMistakesConfig,
    visible: &crate::codebase::ts_source::VisiblePathSnapshot,
    partial: bool,
    load_settings: impl Fn(
        &Path,
        &crate::config::v2::NoMistakesConfig,
        Option<String>,
    ) -> anyhow::Result<crate::codebase::playwright_facts::Settings>,
) -> anyhow::Result<(
    Vec<crate::codebase::playwright_facts::Settings>,
    Vec<PlaywrightPreparationFailure>,
)> {
    if !(plan.playwright_routes || plan.playwright_integration_routes || plan.playwright_selectors)
    {
        return Ok((Vec::new(), Vec::new()));
    }
    if !crate::playwright::config::has_v2_playwright_settings(config) {
        let base = load_settings(root, config, None)?;
        let mut settings = vec![base.clone()];
        if !base.playwright_configs.is_empty() {
            let kit_workspace =
                crate::playwright::sveltekit::detect_sveltekit_workspace(root, visible, None);
            if !kit_workspace.apps.is_empty() {
                let base_root =
                    no_mistakes_invocation::RepoPath::resolve_os_path(root, &base.frontend_root);
                if kit_workspace.app_for_frontend_root(&base_root).is_some() {
                    settings.clear();
                }
                for kit in &kit_workspace.apps {
                    let target = if kit.routes_unreadable {
                        &kit.package_root
                    } else {
                        &kit.routes_dir
                    };
                    let rel = crate::codebase::ts_source::relative_slash_path(root, target);
                    let frontend_root = if rel.is_empty() { ".".to_string() } else { rel };
                    if settings.iter().any(|s| s.frontend_root == frontend_root) {
                        continue;
                    }
                    let mut app = base.clone();
                    app.frontend_root = frontend_root;
                    app.selector_roots = vec![app.frontend_root.clone()];
                    settings.push(app);
                }
            }
        }
        return Ok((settings, Vec::new()));
    }
    let apps = crate::config::v2::frontend_apps_or_default(root, config, &visible.paths_for(root))?;
    let mut settings = Vec::new();
    let mut failures = Vec::new();
    for app in apps {
        match load_settings(root, config, app.project.clone()) {
            Ok(value) => settings.push(value),
            Err(error) if partial => failures.push(PlaywrightPreparationFailure {
                file: None,
                project: None,
                config_name: None,
                message: format!("{error:#}"),
                roots: std::iter::once(&app.route_root)
                    .chain(&app.selector_roots)
                    .map(|path| {
                        crate::codebase::ts_resolver::normalize_path(
                            &no_mistakes_invocation::RepoPath::resolve_os_path(root, path),
                        )
                    })
                    .collect(),
            }),
            Err(error) => return Err(error),
        }
    }
    Ok((settings, failures))
}

/// Whether a spec of `settings` can open a page. Specs and pages are found by
/// path. A config that is not fully readable here counts as having a spec.
pub(crate) fn may_open_pages(
    root: &Path,
    settings: &[crate::codebase::playwright_facts::Settings],
    visible: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> bool {
    use crate::playwright::analysis::pipeline_routes::may_have_routes;
    settings.is_empty()
        || settings.iter().any(|settings| {
            may_have_routes(root, settings, visible)
                && may_have_specs(root, settings, visible).unwrap_or(true)
        })
}

fn may_have_specs(
    root: &Path,
    settings: &crate::codebase::playwright_facts::Settings,
    visible: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> anyhow::Result<bool> {
    use crate::playwright::playwright_config::{load_selected, GraphProjects};
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        ..Default::default()
    };
    let projects = GraphProjects::new(&tsconfig, visible.source_store_for(root));
    let config = load_selected(
        root,
        &settings.playwright_configs,
        settings.project.as_deref(),
        Some(&projects.sources),
        Some(&projects),
    )?;
    crate::playwright::analysis::discover::may_have_test_files(root, settings, &config, visible)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "settings_tests.rs"]
mod tests;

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
        return Ok((vec![load_settings(root, config, None)?], Vec::new()));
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "settings_tests.rs"]
mod tests;

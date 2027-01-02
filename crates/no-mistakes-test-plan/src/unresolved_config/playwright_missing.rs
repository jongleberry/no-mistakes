use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::integration_tests::project_config::resolve_config_path;
use no_mistakes_core::integration_tests::runner_config::PlaywrightConfigProjects;
use no_mistakes_core::tests::{push_unique_warnings, TestPlan, Warning};
use std::collections::BTreeSet;

const WARNING_TYPE: &str = "playwright-project-missing";

pub(super) fn apply(prepared: &PreparedTestPlanRequest, plan: &mut TestPlan) {
    let configs = prepared.playwright_config_projects();
    let policies = &prepared.config.tests.playwright.projects;
    if configs.is_empty() || policies.is_empty() || plan.selected_tests.is_empty() {
        return;
    }
    let targets: BTreeSet<(&str, Option<&str>)> = plan
        .selected_tests
        .iter()
        .flat_map(|test| &test.targets)
        .filter(|target| target.runner == "playwright")
        .filter_map(|target| {
            let project = target.project.as_deref()?;
            policies
                .get(project)
                .is_some_and(|policy| !policy.include.is_empty())
                .then_some((project, target.config.as_deref()))
        })
        .collect();
    let mut emitted = BTreeSet::new();
    let mut warnings = Vec::new();
    for (project, target_config) in targets {
        if emitted.contains(project) {
            continue;
        }
        let matched = target_config.and_then(|raw| {
            let path = resolve_config_path(&prepared.root, raw);
            configs.iter().find(|entry| entry.path == path)
        });
        let warning = match matched {
            Some(entry) => single_config_warning(entry, project),
            None => all_configs_warning(prepared, configs, project),
        };
        if let Some(warning) = warning {
            emitted.insert(project);
            warnings.push(warning);
        }
    }
    push_unique_warnings(&mut plan.warnings, warnings);
}

fn single_config_warning(entry: &PlaywrightConfigProjects, project: &str) -> Option<Warning> {
    if !entry.complete || entry.declared_names.contains(project) {
        return None;
    }
    Some(single_warning(&entry.config, project))
}

fn all_configs_warning(
    prepared: &PreparedTestPlanRequest,
    configs: &[PlaywrightConfigProjects],
    project: &str,
) -> Option<Warning> {
    if !configs.iter().all(|entry| entry.complete)
        || configs
            .iter()
            .any(|entry| entry.declared_names.contains(project))
    {
        return None;
    }
    let mut names: Vec<&str> = configs.iter().map(|entry| entry.config.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    if let [only] = names.as_slice() {
        return Some(single_warning(only, project));
    }
    let file = prepared
        .config
        .tests
        .playwright
        .projects
        .get(project)
        .and_then(|policy| policy.declaration_path.as_deref())
        .or_else(|| prepared.config_path())
        .map(|path| relative_slash_path(&prepared.root, path))
        .unwrap_or_else(|| ".no-mistakes.yml".to_string());
    let list = names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(Warning {
        r#type: WARNING_TYPE.into(),
        file,
        line: None,
        message: format!(
            "Explicit Playwright project `{project}` is not declared in Playwright runner configs ({list}). Declare `{project}` in a runner config, or remove or rename the `tests.playwright.projects.{project}` mapping."
        ),
    })
}

fn single_warning(config: &str, project: &str) -> Warning {
    Warning {
        r#type: WARNING_TYPE.into(),
        file: config.to_string(),
        line: None,
        message: format!(
            "Explicit Playwright project `{project}` is not declared in `{config}`. Declare `{project}` in the runner config, or remove or rename the `tests.playwright.projects.{project}` mapping."
        ),
    }
}

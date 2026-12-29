use super::{NoMistakesConfig, Path};
use crate::config::v2::schema::TestPlanProjectDependency;
use no_mistakes_rule_kernel::paths::resolve_path_preserving_symlinks;

pub(super) fn emit_v2_deprecation_warnings(config: &NoMistakesConfig, path: &Path) {
    for warning in deprecation_warnings(config, path) {
        eprintln!("{warning}");
    }
}

pub(super) fn deprecation_warnings(config: &NoMistakesConfig, path: &Path) -> Vec<String> {
    let mut warnings = unmatched_project_trigger_warnings(config, path);
    if config.test_plan.playwright.deprecated_dependencies_key {
        let path_display = display_path(declaration_path(config, path, "playwright"));
        warnings.push(format!(
            "warning: {path_display}: `test_plan.playwright.dependencies` is deprecated; \
             rename it to `test_plan.playwright.fullSuiteTriggers`"
        ));
    }
    if config.test_plan.vitest.deprecated_dependencies_key {
        let path_display = display_path(declaration_path(config, path, "vitest"));
        warnings.push(format!(
            "warning: {path_display}: `test_plan.vitest.dependencies` is deprecated; \
             rename it to `test_plan.vitest.fullSuiteTriggers`"
        ));
    }
    warnings
}

fn display_path(path: &Path) -> String {
    resolve_path_preserving_symlinks(path).display().to_string()
}

fn declaration_path<'a>(
    config: &'a NoMistakesConfig,
    fallback: &'a Path,
    framework: &str,
) -> &'a Path {
    let key = crate::config::source_locations::ConfigPath::default()
        .key("testPlan")
        .key(framework)
        .key("dependencies");
    config
        .config_provenance
        .origin(&key)
        .map_or(fallback, |(path, _)| path)
}

fn unmatched_project_trigger_warnings(config: &NoMistakesConfig, path: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    for (framework, plan) in super::targeted_triggers::framework_plans(config) {
        for (project, dependency) in &plan.full_suite_triggers.projects {
            if matches!(dependency, TestPlanProjectDependency::Targeted(_))
                || config.projects.contains_key(project)
            {
                continue;
            }
            let key = crate::config::source_locations::ConfigPath::default()
                .key("testPlan")
                .key(framework)
                .key("fullSuiteTriggers")
                .key("projects")
                .key(project);
            let path_display = display_path(
                config
                    .config_provenance
                    .origin(&key)
                    .map_or(path, |(origin, _)| origin),
            );
            warnings.push(format!(
                "warning: {path_display}: `{key}` has no top-level `projects.{project}` and is \
                 ignored; this form is deprecated. Declare `projects.{project}` or move the \
                 paths to `testPlan.{framework}.fullSuiteTriggers.triggers`"
            ));
        }
    }
    warnings
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

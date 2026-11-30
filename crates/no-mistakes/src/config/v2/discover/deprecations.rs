use super::{NoMistakesConfig, Path};
use crate::config::v2::schema::TestPlanProjectDependency;

pub(super) fn emit_v2_deprecation_warnings(config: &NoMistakesConfig, path: &Path) {
    emit_unmatched_project_trigger_warnings(config, path);
    if config.test_plan.playwright.deprecated_dependencies_key {
        let path_display = declaration_path(config, path, "playwright").display();
        eprintln!(
            "warning: {path_display}: `test_plan.playwright.dependencies` is deprecated; \
             rename it to `test_plan.playwright.fullSuiteTriggers`"
        );
    }
    if config.test_plan.vitest.deprecated_dependencies_key {
        let path_display = declaration_path(config, path, "vitest").display();
        eprintln!(
            "warning: {path_display}: `test_plan.vitest.dependencies` is deprecated; \
             rename it to `test_plan.vitest.fullSuiteTriggers`"
        );
    }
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

fn emit_unmatched_project_trigger_warnings(config: &NoMistakesConfig, path: &Path) {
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
            let path_display = config
                .config_provenance
                .origin(&key)
                .map_or(path, |(origin, _)| origin)
                .display();
            eprintln!(
                "warning: {path_display}: `{key}` has no top-level `projects.{project}` and is \
                 ignored; this form is deprecated. Declare `projects.{project}` or move the \
                 paths to `testPlan.{framework}.fullSuiteTriggers.triggers`"
            );
        }
    }
}

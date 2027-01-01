use super::{framework_plan, test_runner, TestFramework};
use anyhow::Result;
use no_mistakes_core::codebase::test_discovery::TestRunner;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, TestPlanProjectDependency};
use no_mistakes_core::tests::plan::relative_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn validate_targeted_targets(
    config: &NoMistakesConfig,
    framework: TestFramework,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
) -> Result<()> {
    let runner = test_runner(framework);
    let projects = prepared.requested_runner_projects(runner)?;
    for (resource_project, dependency) in &framework_plan(config, framework)
        .full_suite_triggers
        .projects
    {
        let TestPlanProjectDependency::Targeted(targeted) = dependency else {
            continue;
        };
        validate_runner_targets(
            &targeted.targets,
            &projects,
            runner,
            prepared,
            &format!("projects.{resource_project}"),
        )?;
    }
    for (index, trigger) in framework_plan(config, framework)
        .full_suite_triggers
        .triggers
        .iter()
        .enumerate()
    {
        if trigger.targets.is_empty() {
            continue;
        }
        validate_runner_targets(
            &trigger.targets,
            &projects,
            runner,
            prepared,
            &format!("triggers[{index}]"),
        )?;
    }
    Ok(())
}

fn validate_runner_targets(
    targets: &[String],
    projects: &[no_mistakes_core::codebase::test_discovery::PreparedRunnerProject],
    runner: TestRunner,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    field_suffix: &str,
) -> Result<()> {
    for (index, target) in targets.iter().enumerate() {
        let matching = projects
            .iter()
            .filter(|project| project.runner_project_arg.as_deref() == Some(target.as_str()))
            .collect::<Vec<_>>();
        let field = format!(
            "{}.testPlan.{}.fullSuiteTriggers.{field_suffix}.targets[{index}]",
            prepared.config_path().map_or_else(
                || "<in-memory config>".to_string(),
                |path| path.display().to_string()
            ),
            runner.as_str()
        );
        match matching.len() {
            1 => {}
            0 => anyhow::bail!(
                "{field} references unknown {} runner project `{target}`",
                runner.as_str()
            ),
            _ => anyhow::bail!(
                "{field} references ambiguous {} runner project `{target}` in configs: {}",
                runner.as_str(),
                matching
                    .iter()
                    .map(|project| project.config.as_deref().unwrap_or("<default>"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
    Ok(())
}

pub(super) fn validate_targeted_tests(
    root: &Path,
    config: &NoMistakesConfig,
    framework: TestFramework,
    discovered_test_files: &HashSet<PathBuf>,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
) -> Result<()> {
    let triggers = &framework_plan(config, framework)
        .full_suite_triggers
        .triggers;
    if triggers.iter().all(|trigger| trigger.tests.is_empty()) {
        return Ok(());
    }
    let runner = test_runner(framework);
    let runner_name = runner.as_str();
    let config_label = prepared.config_path().map_or_else(
        || "<in-memory config>".to_string(),
        |path| path.display().to_string(),
    );
    let discovered_rel: Vec<String> = discovered_test_files
        .iter()
        .map(|path| relative_path(root, path))
        .collect();
    for (trigger_index, trigger) in triggers.iter().enumerate() {
        if trigger.tests.is_empty() {
            continue;
        }
        let compiled = super::compile_ordered_patterns(&trigger.tests)?;
        let field_base =
            format!("{config_label}.testPlan.{runner_name}.fullSuiteTriggers.triggers[{trigger_index}].tests");
        for (pat_index, (raw, pat)) in trigger.tests.iter().zip(&compiled).enumerate() {
            if !pat.is_negated() && !discovered_rel.iter().any(|rel| pat.is_match(rel)) {
                anyhow::bail!(
                    "{field_base}[{pat_index}] pattern `{raw}` matched no discovered {runner_name} tests"
                );
            }
        }
        if !discovered_rel
            .iter()
            .any(|rel| super::matches_ordered(&compiled, rel))
        {
            anyhow::bail!(
                "{field_base} ({}) matched no discovered {runner_name} tests",
                trigger.tests.join(", ")
            );
        }
    }
    Ok(())
}

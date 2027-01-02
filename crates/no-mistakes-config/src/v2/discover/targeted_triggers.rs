use crate::source_locations::ConfigPath;
use crate::v2::schema::{NamedFullSuiteTrigger, NoMistakesConfig, TestPlanProjectDependency};
use anyhow::Result;
use globset::GlobBuilder;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) use crate::v2::test_plan::framework_plans;

pub(super) fn validate(config: &NoMistakesConfig, path: &Path) -> Result<()> {
    for (framework, plan) in framework_plans(config) {
        let framework_path = ConfigPath::default().key("testPlan").key(framework);
        for (environment, policy) in &plan.environments {
            super::test_config::validate_environment(
                policy,
                &framework_path.clone().key("environments").key(environment),
            )?;
        }
        validate_named_triggers(&plan.full_suite_triggers.triggers, path, framework)?;
        for (project, dependency) in &plan.full_suite_triggers.projects {
            let field = framework_path
                .clone()
                .key("fullSuiteTriggers")
                .key("projects")
                .key(project);
            let targeted = match dependency {
                TestPlanProjectDependency::All(_) => continue,
                TestPlanProjectDependency::Patterns(patterns) => {
                    if let Some(index) = patterns
                        .iter()
                        .position(|pattern| glob_body(pattern).is_empty())
                    {
                        let field = field.index(index);
                        return Err(super::path_globs::field_error(
                            field.clone(),
                            format!("{field} must not be blank"),
                        ));
                    }
                    super::test_config::validate_paths(patterns, &field)?;
                    continue;
                }
                TestPlanProjectDependency::Targeted(targeted) => targeted,
            };
            if !config.projects.contains_key(project) {
                return Err(super::path_globs::field_error(
                    field.clone(),
                    format!("{field} references missing top-level projects.{project}"),
                ));
            }
            let base = format!("{}.{field}", path.display());
            validate_paths(&targeted.paths, &base)?;
            if targeted.targets.is_empty() {
                anyhow::bail!("{base}.targets must not be empty");
            }
            validate_targets(&targeted.targets, &base)?;
        }
    }
    Ok(())
}

fn validate_named_triggers(
    triggers: &[NamedFullSuiteTrigger],
    path: &Path,
    framework: &str,
) -> Result<()> {
    for (index, trigger) in triggers.iter().enumerate() {
        let base = format!(
            "{}.testPlan.{framework}.fullSuiteTriggers.triggers[{index}]",
            path.display()
        );
        if trigger.targets.is_empty()
            && trigger.tests.is_empty()
            && trigger.include_changed_tests.is_some()
        {
            anyhow::bail!("{base}.includeChangedTests requires non-empty targets or tests");
        }
        if trigger.paths.is_empty() && trigger.task_inputs.is_empty() {
            anyhow::bail!("{base}.paths must not be empty");
        }
        if !trigger.paths.is_empty() {
            validate_paths(&trigger.paths, &base)?;
        }
        if !trigger.tests.is_empty() {
            validate_pattern_list(&trigger.tests, &base, "tests")?;
        }
        super::check_commands::validate_task_inputs(&trigger.task_inputs, &base)?;
        validate_targets(&trigger.targets, &base)?;
    }
    Ok(())
}

fn validate_paths(paths: &[String], base: &str) -> Result<()> {
    validate_pattern_list(paths, base, "paths")
}

fn validate_pattern_list(patterns: &[String], base: &str, field: &str) -> Result<()> {
    if patterns.is_empty() {
        anyhow::bail!("{base}.{field} must not be empty");
    }
    for (index, pattern) in patterns.iter().enumerate() {
        let normalized = glob_body(pattern);
        if normalized.is_empty() {
            anyhow::bail!("{base}.{field}[{index}] must not be blank");
        }
        GlobBuilder::new(normalized.trim_start_matches("./"))
            .literal_separator(false)
            .build()
            .map_err(|err| {
                anyhow::anyhow!("{base}.{field}[{index}] contains invalid glob `{pattern}`: {err}")
            })?;
    }
    Ok(())
}

fn glob_body(pattern: &str) -> &str {
    let pattern = pattern.trim();
    pattern.strip_prefix('!').unwrap_or(pattern).trim()
}

fn validate_targets(targets: &[String], base: &str) -> Result<()> {
    let mut indexes = BTreeMap::new();
    for (index, target) in targets.iter().enumerate() {
        if target.trim().is_empty() {
            anyhow::bail!("{base}.targets[{index}] must not be blank");
        }
        // Runner-project lookup is exact, so duplicate detection uses the
        // same exact (untrimmed) identity.
        if let Some(previous_index) = indexes.insert(target.as_str(), index) {
            anyhow::bail!(
                "{base}.targets[{index}] duplicates targets[{previous_index}] `{target}`"
            );
        }
    }
    Ok(())
}

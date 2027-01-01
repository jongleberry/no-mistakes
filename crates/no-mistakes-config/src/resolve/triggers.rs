use super::{ResolvedFrameworkTriggers, ResolvedTrigger};
use crate::v2::schema::{
    NamedFullSuiteTrigger, NoMistakesConfig, Project, TestPlanFrameworkConfig,
    TestPlanProjectDependency,
};
use no_mistakes_rule_kernel::paths::{glob_below_directory, glob_in_directory};

pub(super) fn resolved_vitest_triggers(config: &NoMistakesConfig) -> Vec<ResolvedTrigger> {
    resolved_triggers_for(config, &config.test_plan.vitest)
}

pub(super) fn resolved_framework_triggers(
    config: &NoMistakesConfig,
) -> Vec<ResolvedFrameworkTriggers> {
    framework_plans(config)
        .into_iter()
        .filter_map(|(framework, plan)| {
            let triggers = resolved_triggers_for(config, plan);
            (!triggers.is_empty()).then_some(ResolvedFrameworkTriggers {
                framework,
                triggers,
            })
        })
        .collect()
}

use crate::v2::test_plan::framework_plans;

fn resolved_triggers_for(
    config: &NoMistakesConfig,
    plan: &TestPlanFrameworkConfig,
) -> Vec<ResolvedTrigger> {
    let mut triggers = plan
        .full_suite_triggers
        .triggers
        .iter()
        .map(named_trigger)
        .collect::<Vec<_>>();
    for (name, dependency) in &plan.full_suite_triggers.projects {
        if let Some(trigger) = project_trigger(config, name, dependency) {
            triggers.push(trigger);
        }
    }
    triggers
}

fn named_trigger(trigger: &NamedFullSuiteTrigger) -> ResolvedTrigger {
    let structured = !trigger.targets.is_empty() || !trigger.tests.is_empty();
    ResolvedTrigger {
        name: trigger.name.clone(),
        paths: trigger
            .paths
            .iter()
            .map(|pattern| project_relative_pattern(".", pattern))
            .collect(),
        targets: trigger.targets.clone(),
        tests: trigger
            .tests
            .iter()
            .map(|pattern| project_relative_pattern(".", pattern))
            .collect(),
        include_changed_tests: structured.then_some(trigger.include_changed_tests.unwrap_or(false)),
        superseded_by_changes: trigger.superseded_by_changes,
        source: "triggers",
    }
}

fn project_trigger(
    config: &NoMistakesConfig,
    name: &str,
    dependency: &TestPlanProjectDependency,
) -> Option<ResolvedTrigger> {
    let project = config.projects.get(name)?;
    Some(match dependency {
        TestPlanProjectDependency::All(false) => return None,
        TestPlanProjectDependency::All(true) => ResolvedTrigger {
            name: name.to_string(),
            paths: expanded_all_project_paths(name, project),
            targets: Vec::new(),
            tests: Vec::new(),
            include_changed_tests: None,
            superseded_by_changes: false,
            source: "projects",
        },
        TestPlanProjectDependency::Patterns(paths) => ResolvedTrigger {
            name: name.to_string(),
            paths: expand_project_paths(config, name, paths),
            targets: Vec::new(),
            tests: Vec::new(),
            include_changed_tests: None,
            superseded_by_changes: false,
            source: "projects",
        },
        TestPlanProjectDependency::Targeted(targeted) => ResolvedTrigger {
            name: name.to_string(),
            paths: expand_project_paths(config, name, &targeted.paths),
            targets: targeted.targets.clone(),
            tests: Vec::new(),
            include_changed_tests: Some(targeted.include_changed_tests.unwrap_or(false)),
            superseded_by_changes: false,
            source: "projects",
        },
    })
}

fn expand_project_paths(
    config: &NoMistakesConfig,
    project_name: &str,
    paths: &[String],
) -> Vec<String> {
    let root = config
        .projects
        .get(project_name)
        .and_then(|project| project.root.as_deref())
        .unwrap_or(project_name);
    paths
        .iter()
        .map(|pattern| project_relative_pattern(root, pattern))
        .collect()
}

fn expanded_all_project_paths(project_name: &str, project: &Project) -> Vec<String> {
    let root = project.root.as_deref().unwrap_or(project_name);
    if project.include.is_empty() {
        project_root_patterns(root)
    } else {
        project
            .include
            .iter()
            .map(|pattern| project_relative_pattern(root, pattern))
            .collect()
    }
}

fn project_root_patterns(project_root: &str) -> Vec<String> {
    let root = normalize_glob_part(project_root);
    if root.is_empty() || root == "." {
        vec!["**".to_string()]
    } else {
        vec![glob_in_directory(&root, "**")]
    }
}

fn project_relative_pattern(project_root: &str, raw_pattern: &str) -> String {
    let trimmed = raw_pattern.trim();
    let (negated, pattern) = trimmed
        .strip_prefix('!')
        .map_or((false, trimmed), |pattern| (true, pattern.trim()));
    let root = normalize_glob_part(project_root);
    let pattern = normalize_glob_part(pattern);
    let joined = if root.is_empty() || root == "." {
        pattern
    } else {
        glob_below_directory(&root, &pattern)
    };
    if negated {
        format!("!{joined}")
    } else {
        joined
    }
}

fn normalize_glob_part(raw: &str) -> String {
    let mut part = raw.trim().trim_matches('/').to_string();
    while let Some(rest) = part.strip_prefix("./") {
        part = rest.to_string();
    }
    part
}

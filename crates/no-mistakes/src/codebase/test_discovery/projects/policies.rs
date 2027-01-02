use super::runner_config;
use crate::codebase::test_discovery::TestRunner;
use crate::config::v2::schema::{NoMistakesConfig, StringOrList, TestProjectPolicy};
use crate::integration_tests::project_config::prefix_globs;
use crate::integration_tests::types::{
    ConfigProject, DeclaredDeadlines, ModuleNameMapping, VitestSetupDependency,
};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
struct RunnerDetails {
    additional_suites: Vec<no_mistakes_testing_engine::vitest_project_merge::SuitePatterns>,
    setups: Vec<VitestSetupDependency>,
    storage_state: Option<(Vec<String>, bool)>,
    deadlines: DeclaredDeadlines,
    dependencies: Vec<Option<String>>,
    name_unresolved: bool,
    concurrent: bool,
    mapper: Vec<ModuleNameMapping>,
    runtime_aliases: no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases,
    unread_vitest_aliases: Vec<no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias>,
    run_config: Option<no_mistakes_testing_engine::vitest_project_merge::RunConfig>,
}

/// Build only projects described directly by no-mistakes policy without
/// preparing their runner. This reserves explicit cross-runner ownership.
pub(in crate::codebase::test_discovery) fn explicit_policy_projects(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
) -> Vec<ConfigProject> {
    let (configs, policies) = runner_config(config, runner);
    policies
        .iter()
        .filter_map(|(name, policy)| {
            let config = single_config(configs);
            let workspace = workspace_config(config.as_deref());
            configured_project(
                root,
                name,
                policy,
                config,
                workspace,
                RunnerDetails::default(),
            )
        })
        .collect()
}

pub(super) fn apply_explicit_policy_projects(
    root: &Path,
    configs: Option<&StringOrList>,
    policies: &BTreeMap<String, TestProjectPolicy>,
    projects: &mut Vec<ConfigProject>,
) {
    for (name, policy) in policies {
        let matching = projects
            .iter()
            .filter(|candidate| candidate.policy_name.as_deref() == Some(name))
            .map(|candidate| {
                (
                    candidate.config.clone(),
                    candidate.workspace,
                    RunnerDetails {
                        additional_suites: candidate.additional_suites.clone(),
                        setups: candidate.vitest_setup.clone(),
                        storage_state: candidate.playwright_storage_state.clone(),
                        deadlines: candidate.declared_deadlines.clone(),
                        dependencies: candidate.playwright_dependencies.clone(),
                        name_unresolved: candidate.playwright_name_unresolved,
                        concurrent: candidate.vitest_concurrent,
                        mapper: candidate.module_name_mapper.clone(),
                        runtime_aliases: candidate.runtime_aliases.clone(),
                        unread_vitest_aliases: candidate.unread_vitest_aliases.clone(),
                        run_config: candidate.run_config.clone(),
                    },
                )
            })
            .collect::<Vec<_>>();
        let configs = if matching.is_empty() {
            let config = single_config(configs);
            vec![(
                config.clone(),
                workspace_config(config.as_deref()),
                RunnerDetails::default(),
            )]
        } else {
            matching
        };
        let configured = configs
            .into_iter()
            .filter_map(|(config, workspace, runtime)| {
                configured_project(root, name, policy, config, workspace, runtime)
            })
            .collect::<Vec<_>>();
        if !configured.is_empty() {
            projects.retain(|candidate| candidate.policy_name.as_deref() != Some(name));
            projects.extend(configured);
        }
    }
}

fn configured_project(
    root: &Path,
    name: &str,
    policy: &TestProjectPolicy,
    config: Option<String>,
    workspace: bool,
    mut runtime: RunnerDetails,
) -> Option<ConfigProject> {
    if policy.include.is_empty() {
        return None;
    }
    runtime
        .setups
        .extend(crate::integration_tests::project_config::policy_setup_dependencies(root, policy));
    let mut seen = std::collections::HashSet::new();
    runtime.setups.retain(|setup| {
        seen.insert((
            setup.field,
            setup.resolved_path.clone(),
            setup.specifier.clone(),
        ))
    });
    // Policy includes replace runtime patterns. Exclusions cover type tests too.
    let exclude = prefix_globs(root, root, &policy.exclude);
    for suite in &mut runtime.additional_suites {
        if suite.runs_by_default {
            suite.exclude.extend_from_slice(&exclude);
        }
    }
    Some(ConfigProject {
        config,
        run_config: runtime.run_config,
        workspace,
        policy_name: Some(name.to_string()),
        runner_project_arg: Some(name.to_string()),
        scope: None,
        include: prefix_globs(root, root, &policy.include),
        exclude,
        jest: None,
        directory_fallback: None,
        unproven_include: Vec::new(),
        any_folder: Default::default(),
        matcher_warnings: Vec::new(),
        playwright_storage_state: runtime.storage_state,
        vitest_setup: runtime.setups,
        playwright_patterns: None,
        playwright_dependencies: runtime.dependencies,
        playwright_name_unresolved: runtime.name_unresolved,
        module_name_mapper: runtime.mapper,
        vitest_conditions: Default::default(),
        jest_environment: Default::default(),
        runtime_aliases: runtime.runtime_aliases,
        unread_vitest_aliases: runtime.unread_vitest_aliases,
        additional_suites: runtime.additional_suites,
        vitest_concurrent: runtime.concurrent,
        declared_deadlines: runtime.deadlines,
    })
}

fn single_config(configs: Option<&StringOrList>) -> Option<String> {
    let values = configs?.values();
    if values.len() == 1 {
        values.into_iter().next()
    } else {
        None
    }
}

fn workspace_config(config: Option<&str>) -> bool {
    config.is_some_and(|config| {
        crate::integration_tests::is_vitest_project_array_path(Path::new(config))
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

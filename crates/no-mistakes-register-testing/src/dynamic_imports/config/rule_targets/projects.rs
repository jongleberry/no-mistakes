use anyhow::Result;
use no_mistakes_core::codebase::check_facts::RunnerConfigFacts;
use no_mistakes_core::config::v2::schema::{StringOrList, TestProjectPolicy};
use no_mistakes_core::integration_tests::project_config;
use no_mistakes_core::integration_tests::types::{ConfigProject, Framework};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn load(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    policies: &BTreeMap<String, TestProjectPolicy>,
    vitest_directories: &BTreeMap<String, String>,
    project_names: &[&String],
    prepared: Option<(&[PathBuf], &RunnerConfigFacts)>,
) -> Result<Vec<ConfigProject>> {
    if project_names.is_empty() {
        return Ok(Vec::new());
    }
    let mut unresolved = BTreeSet::new();
    let mut projects = Vec::new();
    #[expect(
        clippy::needless_collect,
        reason = "BTreeSet deduplicates and orders project names before loading policies"
    )]
    for name in project_names.iter().copied().collect::<BTreeSet<_>>() {
        if let Some(project) = policies.get(name).and_then(|policy| {
            no_mistakes_core::integration_tests::config::configured_project(root, name, policy)
        }) {
            projects.push(project);
        } else {
            unresolved.insert(name.as_str());
        }
    }
    if !unresolved.is_empty() {
        let recovered = match prepared {
            Some((visible, facts)) => from_facts(root, framework, configs, visible, facts)?,
            None => project_config::load_projects_with_directories(
                root,
                framework,
                configs,
                vitest_directories,
            )?,
        };
        projects.extend(recovered.into_iter().filter(|project| {
            unresolved.contains(project.policy_name.as_deref().unwrap_or("default"))
        }));
    }
    Ok(projects)
}

pub(super) fn load_all(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    policies: &BTreeMap<String, TestProjectPolicy>,
    prepared: Option<(&[PathBuf], &RunnerConfigFacts)>,
) -> Result<Vec<ConfigProject>> {
    let mut projects = match prepared {
        Some((visible, facts)) => from_facts(root, framework, configs, visible, facts)?,
        None => project_config::load_projects(root, framework, configs)?,
    };
    for (name, policy) in policies {
        if let Some(project) =
            no_mistakes_core::integration_tests::config::configured_project(root, name, policy)
        {
            projects.retain(|project| project.policy_name.as_deref() != Some(name));
            projects.push(project);
        }
    }
    Ok(projects)
}

fn from_facts(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    visible: &[PathBuf],
    facts: &RunnerConfigFacts,
) -> Result<Vec<ConfigProject>> {
    let paths = project_config::config_values_from_visible(root, framework, configs, visible);
    let mut projects = Vec::new();
    for raw in paths {
        let path =
            no_mistakes_core::integration_tests::project_config::resolve_config_path(root, &raw);
        let result = facts
            .get(&path)
            .and_then(|facts| facts.projects_for(framework))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "missing prepared {} config projects for {}",
                    framework.as_str(),
                    path.display()
                )
            })?;
        projects.extend(result.map_err(anyhow::Error::from)?);
    }
    Ok(projects)
}

// Bunfig defines an unnamed execution. Named Bun projects come from repository policy.
pub(super) fn bun(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    rules: &[&no_mistakes_core::config::v2::schema::RuleDef],
) -> Vec<ConfigProject> {
    rules
        .iter()
        .flat_map(|rule| &rule.tests.bun)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|name| {
            let policy = config.tests.bun.projects.get(name)?;
            no_mistakes_core::integration_tests::config::configured_project(root, name, policy)
        })
        .collect()
}

pub(in super::super) type BunSelection = (
    no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    super::super::TestFilter,
);

// The CLI may evaluate applications separately. A matching sibling Bun run
// owns its preloads, so they cannot satisfy a different runner's imports.
pub(in super::super) fn sibling_bun(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
) -> Result<Vec<BunSelection>> {
    use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
    let mut selections = Vec::new();
    for rule in &config.rules {
        if rule.enabled && rule.rule == super::super::super::RULE_ID && !rule.tests.bun.is_empty() {
            for project in bun(root, config, &[rule]) {
                selections.push((
                    RulePathFilter::new(root, config, rule)?,
                    super::super::filter::execution(&project, &[])?,
                ));
            }
        }
    }
    Ok(selections)
}

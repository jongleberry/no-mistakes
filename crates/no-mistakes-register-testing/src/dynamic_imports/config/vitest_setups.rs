use super::{build_globset, ConfigSetupData, TestFilter};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::RunnerConfigFacts;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::integration_tests::types::VitestSetupField;
use std::path::Path;

pub(super) fn from_facts(
    root: &Path,
    config: &NoMistakesConfig,
    path: &Path,
    visible: &no_mistakes_core::fx::PathSet,
    facts: &RunnerConfigFacts,
) -> Result<Vec<ConfigSetupData>> {
    let file_facts = facts.get(path).ok_or_else(|| {
        anyhow::anyhow!(
            "missing prepared Vitest config projects for {}",
            path.display()
        )
    })?;
    let projects = file_facts
        .vitest_projects()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "missing prepared Vitest config projects for {}",
                path.display()
            )
        })?
        .map_err(anyhow::Error::from)?;
    if projects.is_empty() && !file_facts.has_config_export() {
        // Named-only helpers supply no runner execution or global setup mocks.
        return Ok(Vec::new());
    }
    let rules = config.rule_applications(super::super::RULE_ID);
    let all = super::project_setups::all_runner_projects(config);
    let selected = rules
        .iter()
        .flat_map(|rule| &rule.tests.vitest)
        .collect::<std::collections::HashSet<_>>();
    projects
        .into_iter()
        .filter(|project| {
            all || project
                .policy_name
                .as_ref()
                .is_some_and(|name| selected.contains(name))
                || (project.policy_name.is_none() && !selected.is_empty())
        })
        .flat_map(|project| {
            // Match test discovery: an explicit named policy owns its universe,
            // while the recovered runner still supplies that project's setups.
            let (include, unproven, exclude, any_folder) = project
                .policy_name
                .as_ref()
                .and_then(|name| config.tests.vitest.projects.get(name))
                .filter(|policy| !policy.include.is_empty())
                .map(|policy| {
                    let include = policy.include.clone();
                    (
                        include,
                        Vec::new(),
                        policy.exclude.clone(),
                        Default::default(),
                    )
                })
                .unwrap_or_else(|| {
                    (
                        // Holds only what rules judge, as for the other rules.
                        project.include.clone(),
                        project.unproven_include.clone(),
                        project.exclude.clone(),
                        project.any_folder.clone(),
                    )
                });
            let aliases =
                no_mistakes_core::codebase::rules::runtime_aliases::Aliases::new(root, &project);
            let name = project.policy_name.clone();
            // The runner parser has already applied extends, independent config
            // files, explicit empty overrides, and project-relative resolution.
            let setup_files = project
                .vitest_setup
                .into_iter()
                .filter(|setup| {
                    setup.field == VitestSetupField::SetupFiles && !setup.config_extends_provenance
                })
                .filter_map(|setup| setup.resolved_path)
                .filter(|path| visible.contains(path))
                .collect::<Vec<_>>();
            let data = |include: &[String], exclude: &[String], unproven| {
                Ok(ConfigSetupData {
                    aliases: Some(aliases.clone()),
                    workspace: project.workspace,
                    filter: TestFilter {
                        alternatives: Vec::new(),
                        include: build_globset(include)?,
                        include_regex: Vec::new(),
                        exclude: build_globset(exclude)?,
                        required: None,
                    },
                    setup_files: setup_files.clone(),
                    explicit_project: false,
                    runner: super::discovery::Runner::Vitest,
                    project_name: name.clone(),
                    unproven,
                })
            };
            // A test that only these patterns match is not judged. Next to a declared
            // project, an import that these setups mock is no finding.
            let possible = [
                (&unproven, &exclude),
                (&any_folder.include, &any_folder.exclude),
            ]
            .into_iter()
            .filter(|(include, _)| !include.is_empty())
            .map(|(include, exclude)| data(include, exclude, true));
            std::iter::once(data(&include, &exclude, false))
                .chain(
                    project
                        .additional_suites
                        .iter()
                        .map(|suite| data(&suite.include, &suite.exclude, false)),
                )
                .chain(possible)
                .collect::<Vec<_>>()
        })
        .collect::<Result<Vec<_>>>()
}

/// Return whether a written include displaces the default names. Complete
/// projects already carry their effective patterns and setup contexts.
pub(super) fn fallback_patterns(
    root: &Path,
    configs: &[super::ConfigFile],
    facts: &RunnerConfigFacts,
    fallback: &mut no_mistakes_core::codebase::testing_analysis::integration::WrittenPatterns,
) -> bool {
    let mut names_tests = false;
    for file in configs
        .iter()
        .filter(|file| file.runner == super::discovery::Runner::Vitest)
    {
        // from_facts validated each config before building the setup contexts.
        let config = &facts[&file.path];
        let patterns = &config.vitest_patterns;
        let base = file.path.parent().unwrap_or(root);
        let normalize =
            |globs: &[String]| super::normalize_matcher_patterns(root, base, globs.to_vec());
        names_tests |= !patterns.include.is_empty();
        // Conditional exports may have no effective project. Keep their
        // written test literals alongside the incomplete-project diagnostic.
        if !config.unresolved_vitest.is_empty() {
            fallback.include.extend(normalize(&patterns.include));
        }
        fallback.exclude.extend(normalize(&patterns.exclude));
    }
    names_tests
}

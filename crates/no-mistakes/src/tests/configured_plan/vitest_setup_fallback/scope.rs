use super::{
    relative_path, BTreeSet, ConfigProject, DiscoveredTests, Path, PathBuf, VitestSetupDependency,
};
use no_mistakes::codebase::test_discovery::{self, compile_any_folder_filter, TestRunner};

pub(in crate::tests::configured_plan) mod extensions;
pub(super) fn resolved_config_trigger_paths(
    setup: &VitestSetupDependency,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
) -> Vec<PathBuf> {
    changed_files
        .iter()
        .chain(deleted_files)
        .map(|path| normalize(path))
        .filter(|changed| {
            setup.trigger_paths.iter().any(|trigger| {
                changed == &normalize(trigger)
                    && !setup.resolver_candidate_paths.contains(trigger)
                    && setup
                        .resolved_path
                        .as_ref()
                        .is_none_or(|resolved| normalize(resolved) != *changed)
            })
        })
        .collect()
}

pub(super) fn deleted_transitive_trigger_paths(
    setup: &VitestSetupDependency,
    deleted_files: &[PathBuf],
) -> Vec<PathBuf> {
    deleted_files
        .iter()
        .map(|path| normalize(path))
        .filter(|deleted| {
            setup
                .transitive_trigger_paths
                .iter()
                .any(|trigger| deleted == &normalize(trigger))
        })
        .collect()
}

pub(super) fn is_unsafe(setup: &VitestSetupDependency) -> bool {
    !setup.config_extends_provenance && (setup.specifier.is_none() || setup.resolved_path.is_none())
}

pub(super) fn trigger_paths(
    framework: crate::tests::TestFramework,
    root: &Path,
    project: &ConfigProject,
    setup: &VitestSetupDependency,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
) -> Vec<PathBuf> {
    use crate::tests::TestFramework;
    let config = config_absolute_path(root, project, setup);
    let declaration = normalize(&setup.declaration_path);
    // Jest roots and Playwright testDir constrain test discovery, not setup module base.
    let scope = project
        .scope
        .as_deref()
        .filter(|_| !matches!(framework, TestFramework::Jest | TestFramework::Playwright))
        .map(|scope| normalize(&crate::config::resolve(root, Path::new(scope))))
        .unwrap_or_else(|| normalize(&setup.resolution_base));
    let mut triggered = BTreeSet::new();
    for changed in changed_files.iter().chain(deleted_files) {
        let changed = normalize(changed);
        let config_or_helper = changed == config
            || changed == declaration
            || setup.trigger_paths.iter().any(|trigger| {
                let trigger = normalize(trigger);
                changed == trigger
                    || (setup.specifier.is_none()
                        && trigger.is_dir()
                        && changed.starts_with(trigger))
            });
        let dynamic_owner_scope = setup.specifier.is_none()
            && setup.unresolved_config_extends.is_none()
            && !setup.config_extends_provenance
            && extensions::candidate(framework, project, setup, &changed)
            && (changed == scope || changed.starts_with(&scope));
        if config_or_helper || dynamic_owner_scope {
            triggered.insert(changed);
        }
    }
    triggered.into_iter().collect()
}

pub(super) fn owner_tests(
    root: &Path,
    project: &ConfigProject,
    discovered: &DiscoveredTests,
    runner_name: &str,
    field: crate::integration_tests::types::VitestSetupField,
) -> Vec<PathBuf> {
    let suites = &project.additional_suites;
    let scoped = project.runner_project_arg.is_none() || suites.iter().any(|s| s.runs_by_default);
    let scope_filter = scoped
        .then(|| test_discovery::runner_candidate_filter(TestRunner::Vitest, project).ok())
        .flatten();
    let any_folder = compile_any_folder_filter(project).ok().flatten();
    discovered
        .tests
        .iter()
        .filter(|test| {
            if scoped {
                let Some(filter) = &scope_filter else {
                    return false;
                };
                let relative = no_mistakes::codebase::ts_source::relative_slash_path(root, test);
                let mut filters = std::iter::once(filter).chain(&any_folder);
                if !filter.uses_setup(&relative, field) || !filters.any(|f| f.is_match(&relative)) {
                    return false;
                }
            }
            if project.runner_project_arg.is_none() {
                return discovered.targets_by_path.get(*test).is_none_or(|targets| {
                    unnamed_project_owns_target(project, targets, runner_name)
                });
            }
            discovered
                .targets_by_path
                .get(*test)
                .is_some_and(|targets| {
                    targets.iter().any(|target| {
                        target.runner == runner_name
                            && target.config.as_deref() == project.command_config()
                            && target.project == project.runner_project_arg
                    })
                })
        })
        .cloned()
        .collect()
}

fn unnamed_project_owns_target(
    project: &ConfigProject,
    targets: &[no_mistakes::codebase::test_discovery::TestExecutionTarget],
    runner_name: &str,
) -> bool {
    let targets = targets
        .iter()
        .filter(|target| target.runner == runner_name)
        .collect::<Vec<_>>();
    if targets.is_empty() {
        return false;
    }
    if !targets
        .iter()
        .any(|target| target.config.is_some() || target.project.is_some())
    {
        return true;
    }
    targets.iter().any(|target| {
        target.config.as_deref() == project.command_config() && target.project.is_none()
    })
}

pub(super) fn owner_is_known(project: &ConfigProject) -> bool {
    project.config.is_some()
        || project.runner_project_arg.is_some()
        || project.policy_name.is_some()
        || project.scope.is_some()
}

pub(super) fn config_path(
    root: &Path,
    project: &ConfigProject,
    setup: &VitestSetupDependency,
) -> String {
    relative_path(root, &config_absolute_path(root, project, setup))
}

fn config_absolute_path(
    root: &Path,
    project: &ConfigProject,
    setup: &VitestSetupDependency,
) -> PathBuf {
    project
        .config
        .as_deref()
        .map(|config| normalize(&crate::config::resolve(root, Path::new(config))))
        .unwrap_or_else(|| normalize(&setup.declaration_path))
}

pub(super) fn project_name(project: &ConfigProject) -> &str {
    project
        .runner_project_arg
        .as_deref()
        .or(project.policy_name.as_deref())
        .unwrap_or("default")
}

fn normalize(path: &Path) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(path)
}

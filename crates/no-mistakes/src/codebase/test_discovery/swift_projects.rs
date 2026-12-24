use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
mod override_files;
pub(super) mod xcode;
use crate::config::v2::schema::{NoMistakesConfig, SwiftConfig, TestProjectPolicy};
use crate::integration_tests::project_config::prefix_globs;
use crate::integration_tests::types::ConfigProject;
pub(super) use override_files::{collect_plan_facts, traversal_projects};
use std::path::{Path, PathBuf};

pub(super) fn swift_projects_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<ConfigProject> {
    swift_projects_and_facts_from_visible(root, config, visible_paths).0
}

pub(super) fn swift_projects_and_facts_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> (Vec<ConfigProject>, crate::codebase::swift::SwiftFactMap) {
    if visible_paths.is_empty()
        || (config.tests.swift.packages.is_empty() && config.tests.swift.xcode.is_empty())
    {
        let facts = crate::codebase::swift::SwiftFactMap::default();
        return (swift_projects_from_facts(root, config, &facts), facts);
    }
    let all_files = crate::codebase::ts_source::discover_files_from_visible(
        root,
        &config.filesystem.skip_directories,
        visible_paths,
    );
    let facts = collect_plan_facts(root, &all_files, config, None);
    let projects = swift_projects_from_facts(root, config, &facts);
    (projects, facts)
}

pub(super) fn swift_projects_from_facts(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &crate::codebase::swift::SwiftFactMap,
) -> Vec<ConfigProject> {
    from_packages(root, config, facts, &facts.packages)
}

fn from_packages(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &crate::codebase::swift::SwiftFactMap,
    packages: &[crate::codebase::swift::SwiftPackageFacts],
) -> Vec<ConfigProject> {
    let mut projects = Vec::new();
    let mut package_entries: Vec<(String, PathBuf, bool)> = config
        .tests
        .swift
        .packages
        .iter()
        .map(|package| {
            let slash = SwiftConfig::normalize_package_key(package);
            let pkg_root = normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                root, &slash,
            ));
            (slash, pkg_root, true)
        })
        .collect();
    for pkg in packages
        .iter()
        .filter(|pkg| pkg.xcode.is_none() && pkg.targets.values().any(|t| t.is_test))
    {
        let pkg_root = normalize_path(&pkg.package_root);
        if !package_entries.iter().any(|(_, seen, _)| seen == &pkg_root) {
            let slash = SwiftConfig::normalize_package_key(&relative_slash_path(root, &pkg_root));
            package_entries.push((slash, pkg_root, false));
        }
    }
    for (package_slash, package_root, explicit) in &package_entries {
        let package_projects = packages
            .iter()
            .find(|candidate| {
                candidate.xcode.is_none()
                    && normalize_path(&candidate.package_root) == *package_root
            })
            .map(|pkg| {
                let complete = !pkg.targets.values().any(|t| t.is_test && t.guessed_root);
                let entries = pkg
                    .targets
                    .values()
                    .filter(|target| target.is_test)
                    .map(|target| {
                        let project = ConfigProject {
                            config: Some(package_slash.to_string()),
                            run_config: None,
                            workspace: false,
                            policy_name: Some(target.name.clone()),
                            runner_project_arg: Some(target.name.clone()),
                            scope: target
                                .roots
                                .first()
                                .filter(|_| complete)
                                .map(|dir| relative_slash_path(root, dir)),
                            include: target
                                .members
                                .iter()
                                .map(|file| {
                                    super::literal_path_glob(&relative_slash_path(root, file))
                                })
                                .collect(),
                            exclude: super::filters::swift_exclusions(root, target),
                            directory_fallback: None,
                            declared_deadlines: Default::default(),
                            matcher_warnings: Vec::new(),
                            vitest_concurrent: false,
                            vitest_setup: Vec::new(),
                            module_name_mapper: Vec::new(),
                        };
                        (target, project)
                    })
                    .collect::<Vec<_>>();
                override_files::configure(root, config, facts, pkg, entries)
            })
            .unwrap_or_default();
        if package_projects.is_empty() && *explicit {
            projects.push(ConfigProject {
                config: Some(package_slash.to_string()),
                run_config: None,
                workspace: false,
                policy_name: Some(package_slash.to_string()),
                runner_project_arg: None,
                scope: Some(package_slash.to_string()),
                include: vec![format!("{package_slash}/Tests/**/*.swift")],
                exclude: Vec::new(),
                directory_fallback: None,
                declared_deadlines: Default::default(),
                matcher_warnings: Vec::new(),
                vitest_concurrent: false,
                vitest_setup: Vec::new(),
                module_name_mapper: Vec::new(),
            });
        } else {
            projects.extend(package_projects);
        }
    }
    xcode::extend_xcode_projects(root, facts, packages, &mut projects);
    apply_configured_projects(root, config, &mut projects);
    projects
}

fn apply_configured_projects(
    root: &Path,
    config: &NoMistakesConfig,
    projects: &mut Vec<ConfigProject>,
) {
    for (name, policy) in &config.tests.swift.projects {
        if let Some(project) =
            configured_swift_project(root, name, policy, &config.tests.swift.packages)
        {
            let normalized_name =
                crate::config::v2::schema::SwiftConfig::normalize_package_key(name);
            if projects.iter().any(|candidate| {
                candidate.config == project.config
                    && candidate.runner_project_arg.as_deref() == Some(name)
            }) {
                continue;
            }
            projects.retain(|candidate| {
                // Only replace package fallback, never a separate YAML alias.
                candidate.runner_project_arg.is_some()
                    || candidate.scope.is_none()
                    || candidate.policy_name.as_deref() != Some(&normalized_name)
            });
            projects.push(project);
        }
    }
}

fn configured_swift_project(
    root: &Path,
    project_name: &str,
    policy: &TestProjectPolicy,
    packages: &[String],
) -> Option<ConfigProject> {
    if policy.include.is_empty() {
        return None;
    }
    Some(ConfigProject {
        config: swift_package_for_policy(project_name, policy, packages),
        run_config: None,
        workspace: false,
        policy_name: Some(project_name.to_string()),
        runner_project_arg: None,
        scope: None,
        include: prefix_globs(root, root, &policy.include),
        exclude: prefix_globs(root, root, &policy.exclude),
        directory_fallback: None,
        declared_deadlines: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_concurrent: false,
        vitest_setup: Vec::new(),
        module_name_mapper: Vec::new(),
    })
}

mod package;
use package::swift_package_for_policy;

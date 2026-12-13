mod override_files;
use crate::config::v2::schema::{NoMistakesConfig, TestProjectPolicy};
use crate::integration_tests::project_config::prefix_globs;
use crate::integration_tests::types::ConfigProject;
use std::path::{Path, PathBuf};

pub(super) fn swift_projects_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<ConfigProject> {
    if visible_paths.is_empty() || config.tests.swift.packages.is_empty() {
        return swift_projects_from_facts(root, config, &Default::default());
    }
    let all_files = crate::codebase::ts_source::discover_files_from_visible(
        root,
        &config.filesystem.skip_directories,
        visible_paths,
    );
    let facts =
        crate::codebase::swift::collect_swift_facts(root, &all_files, &config.tests.swift.packages);
    swift_projects_from_facts(root, config, &facts)
}

pub(super) fn swift_projects_from_facts(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &crate::codebase::swift::SwiftFactMap,
) -> Vec<ConfigProject> {
    let mut projects = Vec::new();
    for package in &config.tests.swift.packages {
        let package_slash = crate::config::v2::schema::SwiftConfig::normalize_package_key(package);
        let package_root = crate::codebase::ts_resolver::normalize_path(
            &no_mistakes_invocation::RepoPath::resolve_os_path(root, &package_slash),
        );
        let package_projects = facts
            .packages
            .iter()
            .find(|candidate| {
                crate::codebase::ts_resolver::normalize_path(&candidate.package_root)
                    == package_root
            })
            .map(|pkg| {
                let complete = !pkg.targets.values().any(|t| t.is_test && t.guessed_root);
                pkg.targets
                    .values()
                    .filter(|target| target.is_test)
                    .map(|target| {
                        let mut project = ConfigProject {
                            config: Some(package_slash.to_string()),
                            workspace: false,
                            policy_name: Some(target.name.clone()),
                            runner_project_arg: Some(target.name.clone()),
                            scope: target.roots.first().filter(|_| complete).map(|dir| {
                                crate::codebase::ts_source::relative_slash_path(root, dir)
                            }),
                            include: target
                                .members
                                .iter()
                                .map(|file| {
                                    super::literal_path_glob(
                                        &crate::codebase::ts_source::relative_slash_path(
                                            root, file,
                                        ),
                                    )
                                })
                                .collect(),
                            exclude: super::filters::swift_exclusions(root, target),
                            declared_deadlines: Default::default(),
                            matcher_warnings: Vec::new(),
                            vitest_concurrent: false,
                            vitest_setup: Vec::new(),
                        };
                        override_files::configure(root, config, facts, pkg, target, &mut project);
                        project
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if package_projects.is_empty() {
            projects.push(ConfigProject {
                config: Some(package_slash.to_string()),
                workspace: false,
                policy_name: Some(package_slash.to_string()),
                runner_project_arg: None,
                scope: Some(package_slash.to_string()),
                include: vec![format!("{package_slash}/Tests/**/*.swift")],
                exclude: Vec::new(),
                declared_deadlines: Default::default(),
                matcher_warnings: Vec::new(),
                vitest_concurrent: false,
                vitest_setup: Vec::new(),
            });
        } else {
            projects.extend(package_projects);
        }
    }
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
        workspace: false,
        policy_name: Some(project_name.to_string()),
        runner_project_arg: None,
        scope: None,
        include: prefix_globs(root, root, &policy.include),
        exclude: prefix_globs(root, root, &policy.exclude),
        declared_deadlines: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_concurrent: false,
        vitest_setup: Vec::new(),
    })
}

fn swift_package_for_policy(
    project_name: &str,
    policy: &TestProjectPolicy,
    packages: &[String],
) -> Option<String> {
    let normalized_project =
        crate::config::v2::schema::SwiftConfig::normalize_package_key(project_name);
    let mut best: Option<String> = None;
    for package in packages {
        let package = crate::config::v2::schema::SwiftConfig::normalize_package_key(package);
        if !package_matches_policy(&normalized_project, policy, &package) {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|current| package.len() > current.len())
        {
            best = Some(package);
        }
    }
    best.or_else(|| {
        packages
            .first()
            .map(|package| crate::config::v2::schema::SwiftConfig::normalize_package_key(package))
    })
}

/// `clients/core` must not own `clients/core-extra/...`. A longer declared
/// package wins when several boundaries match.
fn package_matches_policy(project_name: &str, policy: &TestProjectPolicy, package: &str) -> bool {
    project_name == package
        || policy
            .include
            .iter()
            .any(|glob| glob_matches_package(glob, package))
}

fn glob_matches_package(glob: &str, package: &str) -> bool {
    // Root packages also own unprefixed globs.
    if package.is_empty() {
        return true;
    }
    glob.strip_prefix(package)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

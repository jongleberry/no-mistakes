use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::{NoMistakesConfig, SwiftConfig};
use crate::integration_tests::types::ConfigProject;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub(in crate::codebase::test_discovery) struct XcodeTargetArgs {
    pub scheme: Option<String>,
    pub test_plan: Option<String>,
}

pub(super) fn extend_xcode_projects(
    root: &Path,
    packages: &[SwiftPackageFacts],
    projects: &mut Vec<ConfigProject>,
) {
    for pkg in packages {
        let Some(origin) = &pkg.xcode else {
            continue;
        };
        for binding in &origin.bindings {
            let container_rel = relative_slash_path(root, &binding.container_path);
            for target in pkg.targets.values().filter(|target| target.is_test) {
                if target.members.is_empty() {
                    continue;
                }
                let disabled = binding.is_test_target_disabled(&target.name);
                let member_globs: Vec<String> = target
                    .members
                    .iter()
                    .map(|file| super::super::literal_path_glob(&relative_slash_path(root, file)))
                    .collect();
                let exclude = if disabled {
                    member_globs.clone()
                } else {
                    super::super::filters::swift_exclusions(root, target)
                };
                projects.push(ConfigProject {
                    config: Some(container_rel.clone()),
                    workspace: binding.is_workspace,
                    policy_name: Some(target.name.clone()),
                    runner_project_arg: Some(target.name.clone()),
                    scope: None,
                    include: member_globs,
                    exclude,
                    directory_fallback: None,
                    declared_deadlines: Default::default(),
                    matcher_warnings: Vec::new(),
                    vitest_concurrent: false,
                    vitest_setup: Vec::new(),
                    module_name_mapper: Vec::new(),
                });
            }
        }
    }
}

pub(in crate::codebase::test_discovery) fn xcodebuild_target_for(
    container: &str,
    workspace: bool,
    project: Option<&str>,
    test_file: &str,
    swift_base: Option<&[String]>,
    xcode: Option<&XcodeTargetArgs>,
) -> super::super::targets::TestExecutionTarget {
    let mut runner_args = vec![
        if workspace { "-workspace" } else { "-project" }.to_string(),
        container.to_string(),
    ];
    if let Some(scheme) = xcode.and_then(|x| x.scheme.as_deref()) {
        runner_args.extend(["-scheme".to_string(), scheme.to_string()]);
    }
    if let Some(plan) = xcode.and_then(|x| x.test_plan.as_deref()) {
        runner_args.extend(["-testPlan".to_string(), plan.to_string()]);
    }
    let target = project.unwrap_or_else(|| test_file.split('/').rev().nth(1).unwrap_or(test_file));
    runner_args.push(format!("-only-testing:{target}"));
    super::super::targets::TestExecutionTarget {
        runner: super::super::types::TestRunner::Swift.as_str().to_string(),
        config: Some(container.to_string()),
        workspace,
        project: project.map(str::to_string),
        base_command: swift_base
            .map(|argv| argv.to_vec())
            .unwrap_or_else(|| vec!["xcodebuild".to_string(), "test".to_string()]),
        runner_args,
    }
}

pub(in crate::codebase::test_discovery) fn resolve_xcode_target_args(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    swift_facts: Option<&SwiftFactMap>,
    container: Option<&str>,
    target_name: Option<&str>,
) -> Option<XcodeTargetArgs> {
    let container = container?;
    if !container.ends_with(".xcodeproj") && !container.ends_with(".xcworkspace") {
        return None;
    }
    let normalized = SwiftConfig::normalize_package_key(container);
    if let Some((scheme, test_plan)) =
        swift_facts.and_then(|facts| find_xcode_origin(root, facts, &normalized, target_name))
    {
        return Some(XcodeTargetArgs { scheme, test_plan });
    }
    let entry = config
        .tests
        .swift
        .xcode
        .projects
        .iter()
        .chain(&config.tests.swift.xcode.workspaces)
        .find(|c| SwiftConfig::normalize_package_key(&c.path) == normalized);
    let scheme = entry
        .and_then(|c| c.scheme.as_deref())
        .map(|s| s.trim().to_string())
        .or_else(|| single_shared_scheme(root, &normalized, files));
    let test_plan = entry
        .and_then(|c| c.test_plan.as_deref())
        .map(normalize_plan_name);
    Some(XcodeTargetArgs { scheme, test_plan })
}

fn find_xcode_origin(
    root: &Path,
    facts: &SwiftFactMap,
    normalized_container: &str,
    target_name: Option<&str>,
) -> Option<(Option<String>, Option<String>)> {
    let mut matching = facts.packages.iter().flat_map(|pkg| {
        pkg.xcode
            .iter()
            .flat_map(|origin| origin.bindings.iter())
            .filter_map(move |binding| {
                let rel = SwiftConfig::normalize_package_key(&relative_slash_path(
                    root,
                    &binding.container_path,
                ));
                (rel == normalized_container).then_some((pkg, binding))
            })
    });
    let (_, binding) =
        matching.find(|(pkg, _)| target_name.is_none_or(|name| pkg.targets.contains_key(name)))?;
    Some((binding.scheme.clone(), binding.test_plan.clone()))
}

fn single_shared_scheme(root: &Path, container_rel: &str, files: &[PathBuf]) -> Option<String> {
    let dir = normalize_path(&RepoPath::resolve_os_path(root, container_rel))
        .join("xcshareddata")
        .join("xcschemes");
    let mut found: Vec<String> = files
        .iter()
        .filter(|path| {
            path.parent() == Some(dir.as_path())
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("xcscheme"))
        })
        .filter_map(|path| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        })
        .collect();
    found.sort();
    found.dedup();
    (found.len() == 1).then(|| found.remove(0))
}

fn normalize_plan_name(raw: &str) -> String {
    let trimmed = raw.trim();
    Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|_| trimmed.ends_with(".xctestplan"))
        .unwrap_or(trimmed)
        .to_string()
}

mod args;

use crate::codebase::swift::xcode::{evaluate_file_against_binding, XcodeFileTestPlanMatch};
use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts};
use crate::codebase::ts_source::relative_slash_path;
use crate::integration_tests::types::ConfigProject;
use std::path::Path;

pub(in crate::codebase::test_discovery) use args::{insert_project_targets, XcodeTargetArgs};

pub(super) fn extend_xcode_projects(
    root: &Path,
    facts: &SwiftFactMap,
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
                    let mut ex = super::super::filters::swift_exclusions(root, target);
                    for file in &target.members {
                        if evaluate_file_against_binding(
                            binding,
                            &target.name,
                            facts.files.get(file),
                        ) == XcodeFileTestPlanMatch::AllExcluded
                        {
                            ex.push(super::super::literal_path_glob(&relative_slash_path(
                                root, file,
                            )));
                        }
                    }
                    ex
                };
                projects.push(ConfigProject {
                    config: Some(container_rel.clone()),
                    run_config: None,
                    workspace: binding.is_workspace,
                    policy_name: Some(target.name.clone()),
                    runner_project_arg: Some(target.name.clone()),
                    scope: None,
                    include: member_globs,
                    exclude,
                    jest: None,
                    directory_fallback: None,
                    declared_deadlines: Default::default(),
                    unproven_include: Vec::new(),
                    any_folder: Default::default(),
                    matcher_warnings: Vec::new(),
                    vitest_conditions: Default::default(),
                    runtime_aliases: Default::default(),
                    unread_vitest_aliases: Vec::new(),
                    additional_suites: Vec::new(),
                    vitest_concurrent: false,
                    playwright_storage_state: None,
                    playwright_patterns: None,
                    playwright_dependencies: Vec::new(),
                    playwright_name_unresolved: false,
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
        cwd: None,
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

use super::super::super::targets::{self, TestExecutionTarget};
use super::super::super::types::TestRunner;
use super::super::super::DiscoveryRequest;
use crate::codebase::swift::xcode::{
    evaluate_file_against_binding, normalize_test_plan_name, XcodeFileTestPlanMatch,
};
use crate::codebase::swift::SwiftFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::{NoMistakesConfig, SwiftConfig};
use crate::integration_tests::types::ConfigProject;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) struct XcodeTargetArgs {
    pub scheme: Option<String>,
    pub test_plan: Option<String>,
}

pub(in crate::codebase::test_discovery) fn insert_project_targets(
    request: &DiscoveryRequest<'_>,
    files: &[PathBuf],
    project: &ConfigProject,
    rel: &str,
    matched_targets: &mut BTreeSet<TestExecutionTarget>,
) {
    let base = (request.runner == TestRunner::Swift)
        .then(|| {
            project
                .config
                .as_deref()
                .and_then(|pkg| request.config.tests.swift.base_command_for(pkg))
        })
        .flatten();
    let xcodes = if request.runner == TestRunner::Swift {
        resolve_xcode_target_args(
            request.root,
            request.config,
            files,
            request.swift_facts,
            project.config.as_deref(),
            project.runner_project_arg.as_deref(),
            Some(rel),
        )
    } else {
        Vec::new()
    };
    if xcodes.is_empty() {
        matched_targets.insert(targets::target_for_with_options(
            request.runner,
            project.config.as_deref(),
            project.workspace,
            project.runner_project_arg.as_deref(),
            rel,
            base,
            None,
        ));
        return;
    }
    for xcode in &xcodes {
        matched_targets.insert(targets::target_for_with_options(
            request.runner,
            project.config.as_deref(),
            project.workspace,
            project.runner_project_arg.as_deref(),
            rel,
            base,
            Some(xcode),
        ));
    }
}

pub(in crate::codebase::test_discovery) fn resolve_xcode_target_args(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    swift_facts: Option<&SwiftFactMap>,
    container: Option<&str>,
    target_name: Option<&str>,
    test_file: Option<&str>,
) -> Vec<XcodeTargetArgs> {
    let Some(container) = container else {
        return Vec::new();
    };
    if !container.ends_with(".xcodeproj") && !container.ends_with(".xcworkspace") {
        return Vec::new();
    }
    let normalized = SwiftConfig::normalize_package_key(container);
    if let Some(facts) = swift_facts {
        let found = find_xcode_bindings(root, facts, &normalized, target_name, test_file);
        if !found.is_empty() {
            return found;
        }
    }
    let fallback_scheme = single_shared_scheme(root, &normalized, files);
    let mut results: Vec<XcodeTargetArgs> = config
        .tests
        .swift
        .xcode
        .projects
        .iter()
        .chain(&config.tests.swift.xcode.workspaces)
        .filter(|c| SwiftConfig::normalize_package_key(&c.path) == normalized)
        .map(|entry| XcodeTargetArgs {
            scheme: entry
                .scheme
                .as_deref()
                .map(|s| s.trim().to_string())
                .or_else(|| fallback_scheme.clone()),
            test_plan: entry.test_plan.as_deref().map(normalize_test_plan_name),
        })
        .collect();
    if results.is_empty() {
        results.push(XcodeTargetArgs {
            scheme: fallback_scheme,
            test_plan: None,
        });
    }
    results
}

fn find_xcode_bindings(
    root: &Path,
    facts: &SwiftFactMap,
    normalized_container: &str,
    target_name: Option<&str>,
    test_file: Option<&str>,
) -> Vec<XcodeTargetArgs> {
    let file_path = test_file.map(|rel| normalize_path(&RepoPath::resolve_os_path(root, rel)));
    let file_facts = file_path.as_ref().and_then(|path| facts.files.get(path));
    let mut results = Vec::new();
    let owned = file_path
        .as_ref()
        .zip(target_name)
        .filter(|_| !facts.xcode_target_owners.is_empty())
        .map(|(p, n)| {
            facts
                .xcode_target_owners
                .get(&(p.clone(), n.to_owned()))
                .map_or(&[][..], Vec::as_slice)
        });
    for (idx, pkg) in facts.packages.iter().enumerate() {
        let Some(origin) = &pkg.xcode else { continue };
        let keep = owned.map_or_else(
            || target_name.is_none_or(|n| pkg.targets.contains_key(n)),
            |ids| ids.contains(&idx),
        );
        if !keep {
            continue;
        }
        for binding in &origin.bindings {
            let rel = SwiftConfig::normalize_package_key(&relative_slash_path(
                root,
                &binding.container_path,
            ));
            if rel != normalized_container
                || target_name.is_some_and(|name| {
                    evaluate_file_against_binding(binding, name, file_facts)
                        == XcodeFileTestPlanMatch::AllExcluded
                })
            {
                continue;
            }
            let args = XcodeTargetArgs {
                scheme: binding.scheme.clone(),
                test_plan: binding.test_plan.clone(),
            };
            if !results.contains(&args) {
                results.push(args);
            }
        }
    }
    results
}

fn single_shared_scheme(root: &Path, container_rel: &str, files: &[PathBuf]) -> Option<String> {
    let dir = normalize_path(&RepoPath::resolve_os_path(root, container_rel))
        .join("xcshareddata")
        .join("xcschemes");
    let mut found: Vec<String> = files
        .iter()
        .filter(|p| {
            p.parent() == Some(dir.as_path())
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("xcscheme"))
        })
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_string))
        .collect();
    found.sort();
    found.dedup();
    (found.len() == 1).then(|| found.remove(0))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

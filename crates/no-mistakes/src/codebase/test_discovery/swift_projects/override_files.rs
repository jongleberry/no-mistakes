use super::super::{filters::compile_project_filter, literal_path_glob};
use super::ConfigProject;
use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(super) fn configure(
    root: &Path,
    config: &super::NoMistakesConfig,
    facts: &SwiftFactMap,
    package: &SwiftPackageFacts,
    mut entries: Vec<(&SwiftTargetFacts, ConfigProject)>,
) -> Vec<ConfigProject> {
    let swift = &config.tests.swift;
    let mut computed = Vec::new();
    for (index, (target, project)) in entries.iter_mut().enumerate() {
        let Some(policy) = swift
            .projects
            .get(&target.name)
            .and_then(|policy| {
                super::configured_swift_project(root, &target.name, policy, &swift.packages)
            })
            .filter(|policy| policy.config == project.config)
        else {
            continue;
        };
        let Ok(filter) = compile_project_filter(&policy) else {
            // Let the normal discovery error path report malformed patterns.
            project.include = policy.include;
            project.exclude = policy.exclude;
            continue;
        };
        // Rejected members remain scoped so fallback cannot undo the policy.
        for file in &target.members {
            let rel = relative_slash_path(root, file);
            if !filter.is_match(&rel) {
                project.exclude.push(literal_path_glob(&rel));
            }
        }
        if target.guessed_root {
            computed.push((index, filter));
        }
    }
    if !computed.is_empty() {
        assign(root, facts, package, &mut entries, &computed);
    }
    entries.into_iter().map(|(_, project)| project).collect()
}

fn assign(
    root: &Path,
    facts: &SwiftFactMap,
    package: &SwiftPackageFacts,
    entries: &mut [(&SwiftTargetFacts, ConfigProject)],
    computed: &[(usize, super::super::filters::ProjectTestFilter)],
) {
    // Evaluate all explicit assignments together before accepting a directory
    // guess. A resolved owner always wins, including a non-test target.
    for (file, source) in &facts.files {
        if !file.starts_with(&package.package_root)
            || facts.packages.iter().any(|other| {
                other.package_root != package.package_root
                    && other.package_root.starts_with(&package.package_root)
                    && file.starts_with(&other.package_root)
            })
        {
            continue;
        }
        let owner = source
            .target
            .as_ref()
            .and_then(|name| package.targets.get(name));
        if owner.is_some_and(|target| !target.guessed_root) {
            continue;
        }
        let rel = relative_slash_path(root, file);
        let mut claimed = false;
        for (index, filter) in computed {
            let (target, project) = &mut entries[*index];
            if filter.is_match(&rel) {
                claimed = true;
                if source.target.as_ref() != Some(&target.name) {
                    project.include.push(literal_path_glob(&rel));
                }
            } else if owner.is_none() && filter.excludes(&rel) {
                project.exclude.push(literal_path_glob(&rel));
            }
        }
        if claimed {
            for (index, (target, project)) in entries.iter_mut().enumerate() {
                if source.target.as_ref() == Some(&target.name)
                    && !computed.iter().any(|(i, _)| *i == index)
                {
                    project.exclude.push(literal_path_glob(&rel));
                }
            }
        }
    }
}

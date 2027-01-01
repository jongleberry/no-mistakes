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
    for (target, project) in &mut entries {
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
        let covers_file = |file: &Path| {
            if target.guessed_root {
                belongs(file, package, &facts.packages)
            } else {
                target.roots.iter().any(|dir| file.starts_with(dir))
            }
        };
        for (file, source) in &facts.files {
            if source.target.is_none() && covers_file(file) {
                let rel = relative_slash_path(root, file);
                if filter.excludes(&rel) {
                    project.exclude.push(literal_path_glob(&rel));
                }
            }
        }
    }
    entries.into_iter().map(|(_, project)| project).collect()
}

use crate::codebase::swift::{collect_projected_swift_facts_with_config, SwiftOwners};
use std::path::PathBuf;

fn belongs(file: &Path, package: &SwiftPackageFacts, packages: &[SwiftPackageFacts]) -> bool {
    file.starts_with(&package.package_root)
        && !packages.iter().any(|other| {
            other.package_root != package.package_root
                && other.package_root.starts_with(&package.package_root)
                && file.starts_with(&other.package_root)
        })
}

// Project the plan before parsing files so classification, package edges and
// discovery agree. Ordinary codebase requests keep the manifest projection.
pub(crate) fn collect_plan_facts(
    root: &Path,
    files: &[PathBuf],
    config: &super::NoMistakesConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> SwiftFactMap {
    collect_projected_swift_facts_with_config(
        root,
        files,
        &config.tests.swift.packages,
        config.tests.swift.toolchain_version.as_deref(),
        &config.tests.swift.xcode,
        sources,
        |packages, files, owners| {
            project_owners(root, config, packages, files, owners);
        },
    )
}

// Traversal edges use the manifest. Result filters need the same project
// membership as tests plan, without parsing any Swift file again.
pub(crate) fn traversal_projects(
    root: &Path,
    config: &super::NoMistakesConfig,
    facts: &SwiftFactMap,
) -> Vec<ConfigProject> {
    if config.tests.swift.projects.is_empty() {
        return super::swift_projects_from_facts(root, config, facts);
    }
    let mut packages = facts.packages.clone();
    let files: Vec<_> = facts
        .files
        .keys()
        .chain(&facts.unread_files)
        .cloned()
        .collect();
    let mut owners = facts
        .files
        .iter()
        .filter_map(|(path, source)| Some((path.clone(), (source.target.clone()?, false))))
        .collect();
    project_owners(root, config, &mut packages, &files, &mut owners);
    super::from_packages(root, config, facts, &packages)
}

fn project_owners(
    root: &Path,
    config: &super::NoMistakesConfig,
    packages: &mut [SwiftPackageFacts],
    files: &[PathBuf],
    owners: &mut SwiftOwners,
) {
    for idx in 0..packages.len() {
        let package = &packages[idx];
        let rules = policies(root, config, package);
        if rules.is_empty() {
            continue;
        }
        let changes = files
            .iter()
            .filter(|file| belongs(file, package, packages))
            .filter_map(|file| {
                replacement(root, file, package, owners, &rules).map(|name| (file.clone(), name))
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        for target in packages[idx].targets.values_mut() {
            target.members.retain(|file| !changes.contains_key(file));
        }
        for (file, names) in changes {
            // Keep a stable primary for source analysis and every
            // plausible member for discovery and package edges.
            owners.insert(file.clone(), (names[0].clone(), true));
            for name in names {
                if let Some(target) = packages[idx].targets.get_mut(&name) {
                    target.members.push(file.clone());
                }
            }
        }
    }
}

mod rules;
use rules::{policies, replacement};

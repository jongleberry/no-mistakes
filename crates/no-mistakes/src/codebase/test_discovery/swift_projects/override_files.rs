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
        if target.guessed_root {
            for (file, source) in &facts.files {
                if source.target.is_none() && belongs(file, package, &facts.packages) {
                    let rel = relative_slash_path(root, file);
                    if filter.excludes(&rel) {
                        project.exclude.push(literal_path_glob(&rel));
                    }
                }
            }
        }
    }
    entries.into_iter().map(|(_, project)| project).collect()
}

use crate::codebase::swift::{collect_projected_swift_facts, SwiftOwners};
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
    collect_projected_swift_facts(
        root,
        files,
        &config.tests.swift.packages,
        sources,
        |packages, files, owners| {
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
                        replacement(root, file, package, owners, &rules)
                            .map(|name| (file.clone(), name))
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
        },
    )
}

mod rules;
use rules::{policies, replacement};

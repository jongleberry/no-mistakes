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
                for (file, name) in changes {
                    if let Some(target) = packages[idx].targets.get_mut(&name) {
                        target.members.push(file.clone());
                        owners.insert(file, (name, true));
                    }
                }
            }
        },
    )
}

struct Rule {
    target: String,
    filter: super::super::filters::ProjectTestFilter,
    prefix: PathBuf,
}

fn policies(
    root: &Path,
    config: &super::NoMistakesConfig,
    package: &SwiftPackageFacts,
) -> Vec<Rule> {
    let swift = &config.tests.swift;
    let mut rules = Vec::new();
    for target in package
        .targets
        .values()
        .filter(|t| t.guessed_root && t.is_test)
    {
        let Some(policy) = swift.projects.get(&target.name).and_then(|policy| {
            super::configured_swift_project(root, &target.name, policy, &swift.packages)
        }) else {
            continue;
        };
        if !policy.config.as_ref().is_some_and(|key| {
            no_mistakes_invocation::RepoPath::resolve_os_path(root, key) == package.package_root
        }) {
            continue;
        }
        for pattern in &policy.include {
            let Ok(filter) = super::super::filters::ProjectTestFilter::from_patterns(
                std::slice::from_ref(pattern),
                &policy.exclude,
            ) else {
                continue;
            };
            let literal = pattern
                .split('/')
                .take_while(|part| !part.contains(['*', '?', '[', '{']))
                .collect::<Vec<_>>()
                .join("/");
            let prefix = no_mistakes_invocation::RepoPath::resolve_os_path(root, &literal);
            rules.push(Rule {
                target: target.name.clone(),
                filter,
                prefix,
            });
        }
    }
    rules
}

fn replacement(
    root: &Path,
    file: &Path,
    package: &SwiftPackageFacts,
    owners: &SwiftOwners,
    rules: &[Rule],
) -> Option<String> {
    let owner = owners
        .get(file)
        .and_then(|(name, _)| package.targets.get(name));
    if owner.is_some_and(|t| !t.guessed_root) {
        return None;
    }
    let rel = relative_slash_path(root, file);
    // Only a literal prefix at least as specific as the conventional root
    // can displace a guess. A package-wide filter cannot establish ownership.
    let rule = rules
        .iter()
        .filter(|rule| rule.filter.is_match(&rel))
        .max_by_key(|rule| rule.prefix.components().count())?;
    if let Some(target) = owner {
        if target.name == rule.target
            || !target.roots.iter().any(|dir| rule.prefix.starts_with(dir))
        {
            return None;
        }
    }
    Some(rule.target.clone())
}

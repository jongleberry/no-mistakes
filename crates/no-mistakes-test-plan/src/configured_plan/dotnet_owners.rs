use no_mistakes_core::codebase::dependencies::graph::{dotnet_project_scope, EdgeKind};
use no_mistakes_core::codebase::dotnet::DotnetFactMap;
use no_mistakes_core::tests::{plan::impact_reason_label, SelectedTest};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Owners {
    pub direct: HashSet<String>,
    pub full_suite: bool,
    pub projects: BTreeSet<PathBuf>,
}

/// A linked source has one graph node even when several projects compile it.
/// Attribute each dependency edge to the owners whose prepared project scope
/// supplied it. Direct edits and other reasons still need every owner.
pub fn narrow_linked_targets(
    root: &Path,
    facts: &DotnetFactMap,
    owners: &Owners,
    tests: &mut [SelectedTest],
) {
    let mut scopes = HashMap::new();
    for test in tests.iter_mut().filter(|test| test.targets.len() > 1) {
        if owners.full_suite || owners.direct.contains(&test.test_file) {
            continue;
        }
        if let Some(indices) = affected_owners(root, facts, test, &owners.projects, &mut scopes) {
            test.targets = indices
                .into_iter()
                .map(|i| test.targets[i].clone())
                .collect();
        }
    }
}

fn affected_owners(
    root: &Path,
    facts: &DotnetFactMap,
    test: &SelectedTest,
    projects: &BTreeSet<PathBuf>,
    scopes: &mut HashMap<PathBuf, BTreeSet<PathBuf>>,
) -> Option<BTreeSet<usize>> {
    let dependency = impact_reason_label(EdgeKind::DotnetProjectDependency);
    let mut selected = BTreeSet::new();
    for (index, target) in test.targets.iter().enumerate() {
        let config = no_mistakes_core::codebase::dotnet::resolve_msbuild_path(
            root,
            target.config.as_deref()?,
        );
        if projects.contains(&config) {
            selected.insert(index);
        }
    }
    for reason in &test.reasons {
        if reason.via == ["native source fallback"] {
            continue;
        }
        if reason.via != [dependency] {
            return None;
        }
        let changed = no_mistakes_core::config::resolve(root, Path::new(&reason.changed_file));
        let mut matched = false;
        for (index, target) in test.targets.iter().enumerate() {
            let owner = no_mistakes_core::codebase::dotnet::resolve_msbuild_path(
                root,
                target.config.as_deref()?,
            );
            let owner = &facts.projects.get(&owner)?.project_path;
            let scope = scopes
                .entry(owner.clone())
                .or_insert_with_key(|project| dotnet_project_scope(facts, project));
            if scope.contains(&changed)
                || scope.iter().any(|project| {
                    facts
                        .files_by_project
                        .get(project)
                        .is_some_and(|files| files.contains(&changed))
                })
            {
                selected.insert(index);
                matched = true;
            }
        }
        // An unattributed reason must not lose a runnable target just because
        // another reason matched a known project.
        if !matched {
            return None;
        }
    }
    (!selected.is_empty()).then_some(selected)
}

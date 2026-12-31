use crate::codebase::dependencies::graph::{dotnet_project_scope, DepGraph, EdgeKind, NodeId};
use crate::codebase::dotnet::{resolve_msbuild_path, DotnetFactMap};
use crate::codebase::test_discovery::DiscoveredTests;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(in crate::tests) type Projects<'a> = (&'a DotnetFactMap, &'a DiscoveredTests);

/// Narrow only when every first hop is a known project input edge. A source
/// edit or a separate consumer of the input still needs ordinary traversal.
pub(super) fn input_projects(
    graph: &DepGraph,
    facts: &DotnetFactMap,
    changed: &Path,
) -> Option<BTreeSet<PathBuf>> {
    if !facts.failed_projects.is_empty() || changed.extension().is_some_and(|ext| ext == "cs") {
        return None;
    }
    if facts.projects.contains_key(changed) {
        return Some(BTreeSet::from([changed.to_owned()]));
    }
    let mut owners = BTreeSet::new();
    for (node, kind) in graph.dependents_of_node(&NodeId::file(changed))? {
        let NodeId::File(path) = node else {
            return None;
        };
        if *kind != EdgeKind::DotnetProjectDependency {
            return None;
        }
        let project = facts.projects.get(path.as_ref())?;
        owners.insert(project.project_path.clone());
    }
    (!owners.is_empty()).then_some(owners)
}

#[derive(Default)]
pub(super) struct InputScope {
    scopes: HashMap<PathBuf, BTreeSet<PathBuf>>,
}

impl InputScope {
    // A shared Compile file joins unrelated projects in the file graph.
    // Require a project path from at least one runnable owner of this test.
    pub(super) fn reaches(
        &mut self,
        root: &Path,
        (facts, discovered): Projects<'_>,
        inputs: &BTreeSet<PathBuf>,
        test: &Path,
    ) -> bool {
        let Some(targets) = discovered.targets_by_path.get(test) else {
            return true;
        };
        targets.is_empty()
            || targets.iter().any(|target| {
                let Some(config) = &target.config else {
                    return true;
                };
                let owner = resolve_msbuild_path(root, config);
                let scope = self
                    .scopes
                    .entry(owner)
                    .or_insert_with_key(|path| dotnet_project_scope(facts, path));
                scope.iter().any(|path| {
                    inputs.contains(path)
                        || facts
                            .projects
                            .get(path)
                            .is_none_or(|p| p.xml_error.is_some())
                })
            })
    }
}

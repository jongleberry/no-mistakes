use no_mistakes_core::codebase::dependencies::graph::{
    dotnet_project_scope, DepGraph, EdgeKind, NodeId,
};
use no_mistakes_core::codebase::dotnet::{resolve_msbuild_path, DotnetFactMap};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub type Projects<'a> = (&'a DotnetFactMap, &'a DiscoveredTests);

/// Ignore resource hops from file readers when checking project ownership.
/// Every other first hop must be a known project input edge. Source edits
/// and other consumers still need ordinary traversal.
pub(super) fn input_projects(
    graph: &DepGraph,
    facts: &DotnetFactMap,
    changed: &Path,
) -> Option<BTreeSet<PathBuf>> {
    if !facts.failed_projects.is_empty() || changed.extension().is_some_and(|ext| ext == "cs") {
        return None;
    }
    if facts.projects.contains_key(changed) {
        // A project file can also be data for another project. Its graph
        // neighbors include compiled sources, so use the prepared input sets.
        let mut owners = BTreeSet::from([changed.to_owned()]);
        for project in facts.projects.values() {
            if project.copied_files.contains(changed)
                || project.build_inputs.contains(changed)
                || project.item_links.contains(changed)
            {
                owners.insert(project.project_path.clone());
            }
        }
        return Some(owners);
    }
    let mut owners = BTreeSet::new();
    for (node, kind) in graph.dependents_of_node(&NodeId::file(changed))? {
        if *kind == EdgeKind::Resource {
            continue;
        }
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
    // None means the absence of a reference cannot rule out this owner.
    scopes: HashMap<PathBuf, Option<BTreeSet<PathBuf>>>,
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
                    .or_insert_with_key(|path| complete_scope(facts, path));
                scope
                    .as_ref()
                    .is_none_or(|paths| !paths.is_disjoint(inputs))
            })
    }
}

pub(super) fn complete_scope(facts: &DotnetFactMap, owner: &Path) -> Option<BTreeSet<PathBuf>> {
    let scope = dotnet_project_scope(facts, owner);
    for path in &scope {
        let project = facts.projects.get(path)?;
        // An import or a framework condition can add references even when
        // every visible ProjectReference resolved successfully.
        if project.xml_error.is_some()
            || project.without_framework
            || project.incomplete_evaluated_references
            || !project.unresolved_project_references.is_empty()
            || !project.skipped_imports.is_empty()
            || !project.import_xml_errors.is_empty()
        {
            return None;
        }
    }
    Some(scope)
}

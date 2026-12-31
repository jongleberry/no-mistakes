use super::{EdgeKind, NodeId, Path, PathParents};
use crate::codebase::dependencies::graph::dotnet_project_scope;
use crate::codebase::dotnet::DotnetFactMap;
use std::collections::BTreeSet;

pub(super) struct Scope<'a> {
    facts: &'a DotnetFactMap,
    consumers: BTreeSet<&'a Path>,
}

fn native(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::DotnetReference | EdgeKind::DotnetUsing | EdgeKind::DotnetProjectDependency
    )
}

impl<'a> Scope<'a> {
    pub(super) fn new(facts: &'a DotnetFactMap, changed: &Path) -> Option<Self> {
        let file = facts.files.get(changed)?;
        file.project.as_ref()?;
        if !facts.failed_projects.is_empty()
            || facts.projects.values().any(|p| {
                p.xml_error.is_some()
                    || !p.import_xml_errors.is_empty()
                    || !p.unresolved_project_references.is_empty()
                    || p.uncertain_removed_files.contains(changed)
                    || p.speculative_files.contains(changed)
                    || p.project_references
                        .iter()
                        .any(|r| !facts.projects.contains_key(r))
            })
        {
            return None;
        }
        let consumers = facts
            .projects
            .keys()
            .filter(|owner| {
                dotnet_project_scope(facts, owner).iter().any(|p| {
                    facts
                        .files_by_project
                        .get(p)
                        .is_some_and(|files| files.contains(changed))
                })
            })
            .map(|p| p.as_path())
            .collect::<BTreeSet<_>>();
        (!consumers.is_empty()).then_some(Self { facts, consumers })
    }

    // One file node can stand for multiple compilations. A native path
    // through it may continue only in a compilation that can see the seed.
    // Resource and cross-language paths have no such restriction.
    pub(super) fn allows(
        &self,
        current: &NodeId,
        next: &NodeId,
        kind: EdgeKind,
        parents: &PathParents,
    ) -> bool {
        let (NodeId::File(path), NodeId::File(target)) = (current, next) else {
            return true;
        };
        if !native(kind)
            || !self
                .facts
                .files
                .get(path.as_ref())
                .is_some_and(|f| !f.uncertain_resolution_projects.is_empty())
        {
            return true;
        }
        let Some(file) = self.facts.files.get(target.as_ref()) else {
            return true;
        };
        if file
            .project
            .as_deref()
            .is_none_or(|p| self.consumers.contains(p))
            || file
                .uncertain_resolution_projects
                .iter()
                .any(|p| self.consumers.contains(p.as_path()))
        {
            return true;
        }
        let mut cursor = current;
        while let Some((parent, edge)) = parents.get(cursor) {
            if !native(*edge) {
                return true;
            }
            cursor = parent;
        }
        self.facts.projects.values().any(|p| {
            [path, target].iter().any(|file| {
                p.speculative_files.contains(file.as_ref())
                    || p.uncertain_removed_files.contains(file.as_ref())
            })
        })
    }
}

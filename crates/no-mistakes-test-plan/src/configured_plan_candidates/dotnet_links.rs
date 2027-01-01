use super::dotnet_inputs::{complete_scope, Projects};
use super::{EdgeKind, NodeId, Path};
use no_mistakes_core::codebase::dotnet::DotnetFactMap;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use std::collections::BTreeSet;

pub(super) struct Scope<'a> {
    unrelated: BTreeSet<String>,
    discovered: &'a DiscoveredTests,
    facts: &'a DotnetFactMap,
    consumers: BTreeSet<&'a Path>,
}

pub(super) fn native(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::DotnetReference | EdgeKind::DotnetUsing | EdgeKind::DotnetProjectDependency
    )
}

impl<'a> Scope<'a> {
    pub(super) fn new(
        root: &'a Path,
        (facts, discovered): Projects<'a>,
        changed: &Path,
    ) -> Option<Self> {
        let file = facts.files.get(changed)?;
        file.project.as_ref()?;
        if !facts.failed_projects.is_empty()
            || facts.projects.values().any(|p| {
                p.uncertain_removed_files.contains(changed) || p.speculative_files.contains(changed)
            })
        {
            return None;
        }
        let shared =
            !file.uncertain_resolution_projects.is_empty() && facts.unread_files.is_empty();
        let mut consumers = BTreeSet::new();
        let mut unrelated = BTreeSet::new();
        for owner in facts.projects.keys() {
            let scope = complete_scope(facts, owner);
            // Only compile dependencies permit a native edge to cross a
            // shared node. Runtime evidence can keep a reachable runner, but
            // must not create new compilation paths.
            if scope
                .as_ref()
                .is_none_or(|paths| paths.iter().any(|p| consumes(facts, p, changed)))
            {
                consumers.insert(owner.as_path());
            } else if shared
                && scope.is_some_and(|paths| {
                    paths
                        .iter()
                        .all(|p| !facts.may_observe_source(&facts.projects[p], changed))
                })
            {
                unrelated.insert(super::relative_path(root, owner));
            }
        }
        if consumers.is_empty() {
            return None;
        }
        Some(Self {
            unrelated,
            discovered,
            facts,
            consumers,
        })
    }

    // The application may use a linked helper even when the test project
    // compiling that same helper has no dependency on the edited file.
    pub(super) fn runnable(&self, test: &NodeId) -> bool {
        let Some(targets) = test
            .as_file()
            .and_then(|path| self.discovered.targets_by_path.get(path))
        else {
            return true;
        };
        targets.is_empty()
            || targets.iter().any(|target| {
                target
                    .config
                    .as_ref()
                    .is_none_or(|config| !self.unrelated.contains(config))
            })
    }

    // One file node can stand for multiple compilations. A native path
    // through it may continue only in a compilation that can see the seed.
    // Resource and cross-language paths have no such restriction.
    pub(super) fn allows(&self, current: &NodeId, next: &NodeId) -> bool {
        let (NodeId::File(path), NodeId::File(target)) = (current, next) else {
            return true;
        };
        if !self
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
        self.facts.projects.values().any(|p| {
            [path, target].iter().any(|file| {
                p.speculative_files.contains(file.as_ref())
                    || p.uncertain_removed_files.contains(file.as_ref())
            })
        })
    }
}

fn consumes(facts: &DotnetFactMap, path: &Path, changed: &Path) -> bool {
    let project = &facts.projects[path];
    !project.unresolved_compile_includes.is_empty()
        || project.copied_files.contains(changed)
        || project.item_links.contains(changed)
        || project.build_inputs.contains(changed)
        || project.widened_compile_files.contains(changed)
        || facts
            .files_by_project
            .get(path)
            .is_some_and(|files| files.contains(changed))
}

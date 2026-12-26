use super::{plan, DepGraph, NodeId, Path, SelectedTest, TestFileFilter};
use crate::tests::configured_plan::lockfile_seeds::package_scope::ScopedImporterStart;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// Reuse the caller's scoped traversal. Only the last, uncertain step
/// belongs to the plan. Never add it to the dependency graph.
pub(in crate::tests) struct Trace<'a> {
    pub(super) changed: &'a str,
    starts: &'a [NodeId],
    parents: &'a plan::PathParents,
    deleted: bool,
}

impl<'a> Trace<'a> {
    pub(in crate::tests) fn from_node(
        start: &'a NodeId,
        parents: &'a plan::PathParents,
        changed: &'a str,
    ) -> Self {
        Self {
            changed,
            starts: std::slice::from_ref(start),
            parents,
            deleted: false,
        }
    }

    pub(in crate::tests) fn deleted(mut self) -> Self {
        self.deleted = true;
        self
    }

    pub(in crate::tests) fn package(
        start: &'a ScopedImporterStart,
        parents: &'a plan::PathParents,
        changed: &'a str,
    ) -> Self {
        let starts = match start {
            ScopedImporterStart::Direct(nodes) => nodes.as_slice(),
            // Scoped importers have a parent link to the package already.
            ScopedImporterStart::Prefixed(_) => &[],
        };
        Self {
            changed,
            starts,
            parents,
            deleted: false,
        }
    }

    pub(in crate::tests) fn merge(
        self,
        root: &Path,
        graph: &DepGraph,
        filter: &TestFileFilter,
        selected: &mut HashMap<PathBuf, SelectedTest>,
    ) -> bool {
        let candidates = self.candidates(root, graph, None, Some(filter));
        for test in &candidates {
            plan::merge_selected_by_test_file(root, selected, test);
        }
        !candidates.is_empty()
    }

    pub(super) fn inputs(
        &self,
        root: &Path,
        graph: &DepGraph,
    ) -> BTreeMap<PathBuf, (Vec<String>, Vec<String>)> {
        let mut inputs = BTreeMap::new();
        let hooks = graph
            .possible_playwright_hooks()
            .flat_map(|project| project.setups.iter().map(|(hook, _)| hook.as_path()))
            .collect::<std::collections::HashSet<_>>();
        if hooks.is_empty() {
            return inputs;
        }
        for node in self.starts.iter().chain(self.parents.keys()) {
            let Some(path) = node.as_file().filter(|path| hooks.contains(path)) else {
                continue;
            };
            let mut chain = vec![plan::slash_node_name(node, root)];
            let mut via = Vec::new();
            let mut current = node;
            while let Some((parent, edge)) = self.parents.get(current) {
                chain.push(plan::slash_node_name(parent, root));
                via.push(plan::impact_reason_label(*edge).to_owned());
                current = parent;
            }
            if self.deleted {
                chain.push(self.changed.to_owned());
                via.push("deleted-dependency".to_owned());
            }
            chain.reverse();
            via.reverse();
            let candidate = (chain, via);
            if inputs
                .get(path)
                .is_none_or(|prior: &(Vec<String>, Vec<String>)| {
                    (candidate.0.len(), &candidate) < (prior.0.len(), prior)
                })
            {
                inputs.insert(path.to_path_buf(), candidate);
            }
        }
        inputs
    }
}

use super::{DepGraph, LockfileChangedPackage, NodeId};
use no_mistakes::codebase::ts_resolver::alternate_node_builtin_specifier;
use no_mistakes::codebase::workspace_resolution::package_name_and_subpath;
use std::collections::{BTreeSet, HashMap};

type Targets = HashMap<String, BTreeSet<NodeId>>;

pub(in crate::tests) struct PackageSubpaths {
    modules: Targets,
    files: Targets,
}

impl PackageSubpaths {
    pub(in crate::tests) fn of(graph: &DepGraph, changes: &[LockfileChangedPackage]) -> Self {
        let mut modules = Targets::new();
        let mut files = Targets::new();
        for change in changes {
            modules.entry(change.package_name.clone()).or_default();
            if change.resolution_change {
                files.entry(change.package_name.clone()).or_default();
            }
        }
        if !modules.is_empty() {
            for (node, specifier) in graph.imported_modules() {
                // assert/strict belongs to Node, not the npm package.
                if alternate_node_builtin_specifier(specifier).is_none() {
                    record(&mut modules, specifier, || node.clone());
                }
            }
        }
        // A resolved subpath has a file edge and may never touch the root entry.
        if !files.is_empty() {
            for (_, imports) in graph.local_import_resolutions() {
                for (specifier, target, _) in imports {
                    if let Some(path) = target {
                        record(&mut files, specifier, || NodeId::file(path.to_owned()));
                    }
                }
            }
        }
        Self { modules, files }
    }

    pub(super) fn nodes(&self, change: &LockfileChangedPackage) -> impl Iterator<Item = &NodeId> {
        let modules = self.modules.get(&change.package_name);
        let files = self
            .files
            .get(&change.package_name)
            .filter(|_| change.resolution_change);
        modules.into_iter().chain(files).flatten()
    }
}

fn record(targets: &mut Targets, specifier: &str, node: impl FnOnce() -> NodeId) {
    if let Some((package, Some(_))) = package_name_and_subpath(specifier) {
        if let Some(nodes) = targets.get_mut(&package) {
            nodes.insert(node());
        }
    }
}

//! The discovered projects, indexed by what a dependency names them with.

use super::nx_projects::NxNode;
use std::collections::BTreeMap;

pub(super) struct NxProjects {
    pub(super) nodes: Vec<NxNode>,
    by_package: BTreeMap<String, Vec<usize>>,
    by_root: BTreeMap<String, usize>,
    /// Some manifest cannot be read, so a dependency that matches nothing may name it.
    pub(super) any_unnamed: bool,
}

impl NxProjects {
    pub(super) fn new(nodes: Vec<NxNode>) -> Self {
        let mut by_package: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut by_root = BTreeMap::new();
        for (index, node) in nodes.iter().enumerate() {
            if let Some(name) = &node.package_name {
                by_package.entry(name.clone()).or_default().push(index);
            }
            by_root.entry(node.root.clone()).or_insert(index);
        }
        let any_unnamed = nodes.iter().any(|node| node.unnamed);
        Self {
            nodes,
            by_package,
            by_root,
            any_unnamed,
        }
    }

    pub(super) fn with_package(&self, name: &str) -> &[usize] {
        self.by_package.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn at_root(&self, root: &str) -> Option<usize> {
        self.by_root.get(root).copied()
    }
}

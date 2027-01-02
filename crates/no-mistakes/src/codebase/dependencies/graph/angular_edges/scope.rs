//! Keep one traversal inside a single Angular build.

use super::super::{DepGraph, EdgeKind, NodeEntry, NodeId};
use super::AngularGraphData;
use crate::codebase::angular_workspace::BuildVariant;
use crate::fx::FxHashMap;
use std::path::Path;

/// Which `angular-file-replacement` edges one traversal may cross.
#[derive(Clone, Copy)]
pub(crate) enum ReplacementScope<'a> {
    /// Every edge, as when no build is isolated.
    All,
    /// Ordinary edges only.
    Without,
    /// Ordinary edges and the edges of one build variant.
    Only(&'a BuildVariant),
}

impl DepGraph {
    /// Run `traverse` so that no path mixes two builds. The ordinary edges are
    /// walked once, then once more for each variant a replacement edge on the
    /// way belongs to, and the results are merged. Without replacement edges
    /// this is a single unrestricted walk.
    pub(in crate::codebase::dependencies::graph) fn isolating_builds(
        &self,
        reverse: bool,
        traverse: impl Fn(ReplacementScope<'_>) -> Vec<NodeEntry>,
    ) -> Vec<NodeEntry> {
        if !self.angular.has_edges() {
            return traverse(ReplacementScope::All);
        }
        let mut merged = traverse(ReplacementScope::Without);
        let reached = traverse(ReplacementScope::All);
        let crossed: crate::fx::PathSet = reached
            .iter()
            .filter(|entry| entry.via.contains(&EdgeKind::AngularFileReplacement))
            .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
            .collect();
        let variants = self.angular.variants_touching(&crossed, reverse);
        if variants.is_empty() {
            return merged;
        }
        let mut index: FxHashMap<NodeId, usize> = FxHashMap::default();
        for (position, entry) in merged.iter().enumerate() {
            index.insert(entry.node.clone(), position);
        }
        for variant in &variants {
            for entry in traverse(ReplacementScope::Only(variant)) {
                match index.get(&entry.node) {
                    Some(&position) => {
                        let slot = &mut merged[position];
                        for kind in entry.via {
                            super::super::add_via_kind_to(&mut slot.via, kind);
                        }
                        slot.roles = slot.roles.union(entry.roles);
                        slot.depth = slot.depth.min(entry.depth);
                    }
                    None => {
                        index.insert(entry.node.clone(), merged.len());
                        merged.push(entry);
                    }
                }
            }
        }
        merged.sort_by_key(|entry| entry.depth);
        merged
    }
}

impl DepGraph {
    /// Record the explicit Angular configuration a test plan runs with.
    #[doc(hidden)]
    pub fn set_angular_configuration(&mut self, configuration: Option<String>) {
        self.angular.set_configuration(configuration);
    }

    #[doc(hidden)]
    pub fn angular(&self) -> &AngularGraphData {
        &self.angular
    }
}

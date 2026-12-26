use super::{DepGraph, EdgeKind, GraphFiles, NodeId};
use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, VersionGap};

impl DepGraph {
    pub(super) fn visible_version_gaps(
        workspace: &IndexedWorkspaceMap,
        files: &GraphFiles,
    ) -> Vec<VersionGap> {
        let mut gaps = workspace.version_gaps();
        gaps.retain(|gap| files.contains_visible(&gap.reader));
        for gap in &mut gaps {
            gap.candidates.retain(|path| files.contains_visible(path));
        }
        gaps
    }

    pub fn version_gaps(&self) -> &[VersionGap] {
        &self.version_gaps
    }

    /// Test plans alone follow every declaration candidate. These edges must
    /// stay outside the graph shared with rules and ordinary traversals.
    pub fn link_possible_type_readers(&mut self) {
        let mut edges = Vec::new();
        for gap in self.version_gaps() {
            for file in &gap.candidates {
                edges.push((
                    NodeId::file(&gap.reader),
                    NodeId::file(file),
                    EdgeKind::WorkspaceTypeImport,
                ));
            }
        }
        self.append_canonical_edges(edges);
    }
}

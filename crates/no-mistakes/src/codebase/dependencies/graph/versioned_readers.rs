use super::{DepGraph, EdgeKind, GraphFiles, NodeId};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;

impl DepGraph {
    /// Test plans alone follow every declaration candidate. These edges must
    /// stay outside the graph shared with rules and ordinary traversals.
    pub fn link_possible_type_readers(
        &mut self,
        workspace: &IndexedWorkspaceMap,
        files: &GraphFiles,
    ) {
        let mut edges = Vec::new();
        for gap in workspace.version_gaps() {
            if !files.contains_visible(&gap.reader) {
                continue;
            }
            for path in gap.candidates {
                if let Some(file) = files.visible_path(&path) {
                    edges.push((
                        NodeId::file(&gap.reader),
                        NodeId::file(file),
                        EdgeKind::WorkspaceTypeImport,
                    ));
                }
            }
        }
        self.append_canonical_edges(edges);
    }
}

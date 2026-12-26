use super::{DepGraph, EdgeKind, GraphFiles, NodeId};
use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, VersionGap};

impl DepGraph {
    /// A symbol-only walk cannot reach uncertain file-level imports. Widen
    /// only if the requested file is a possible declaration for a reader.
    pub fn test_symbol_starts(&self, file: &std::path::Path, symbol: &str) -> Vec<NodeId> {
        let mut starts = vec![NodeId::symbol(file, symbol.to_owned())];
        if self
            .version_gaps()
            .iter()
            .any(|gap| gap.candidates.iter().any(|p| p == file))
        {
            starts.push(NodeId::file(file));
        }
        starts
    }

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

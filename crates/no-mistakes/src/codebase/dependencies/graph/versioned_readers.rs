use super::{DepGraph, EdgeKind, FileImportTargets, GraphFiles, NodeId};
use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, VersionGap};
use std::path::Path;

impl DepGraph {
    /// A symbol-only walk cannot reach uncertain file-level imports. Widen
    /// only if the requested file is a candidate for a reader.
    pub fn test_symbol_starts(&self, file: &Path, symbol: &str) -> Vec<NodeId> {
        let mut starts = vec![NodeId::symbol(file, symbol.to_owned())];
        let owner = NodeId::file(file);
        let possible = self.dependents_of_node(&owner).is_some_and(|neighbors| {
            neighbors.iter().any(|(reader, _)| {
                reader
                    .as_file()
                    .is_some_and(|path| self.has_possible_import(path, file))
            })
        });
        if possible
            || self
                .version_gaps()
                .iter()
                .any(|gap| gap.candidates.iter().any(|p| p == file))
        {
            starts.push(owner);
        }
        starts
    }

    fn has_possible_import(&self, reader: &Path, target: &Path) -> bool {
        self.import_targets
            .get(reader)
            .and_then(FileImportTargets::extras)
            .is_some_and(|extras| {
                extras
                    .possible_edges
                    .iter()
                    .any(|(_, to, _)| to.as_file() == Some(target))
            })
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

    /// Workspace gaps are in reader order. Visibility filtering preserves it,
    /// so widening needs only this reader's package imports.
    pub fn may_read_versioned_declaration(&self, reader: &Path, declaration: &Path) -> bool {
        let gaps = self.version_gaps();
        let start = gaps.partition_point(|gap| gap.reader.as_path() < reader);
        gaps[start..]
            .iter()
            .take_while(|gap| gap.reader == reader)
            .any(|gap| gap.candidates.iter().any(|file| file == declaration))
    }

    /// Test plans alone follow declaration and missing-base candidates. These edges must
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
        for targets in self.import_targets.values() {
            if let Some(extras) = targets.extras() {
                edges.extend(extras.possible_edges.iter().cloned());
            }
        }
        self.append_canonical_edges(edges);
    }
}

impl DepGraph {
    /// Test-planning-only queue projections. Impacted generic checks must not
    /// follow them, while configured queue edges remain ordinary graph edges.
    #[doc(hidden)]
    pub fn is_test_plan_queue_edge(&self, from: &NodeId, to: &NodeId, kind: EdgeKind) -> bool {
        self.test_plan_queue_edges
            .contains(&(from.clone(), to.clone(), kind))
    }
}
